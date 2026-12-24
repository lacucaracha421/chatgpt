use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use super::{
    collection_authority::{
        collection_name_held_by_trash, collection_write_status, editable_work,
        enqueue_collection_command, enqueue_work_changes, optimistic_collection_trash,
        predicted_collection_revision,
    },
    error::LibraryError,
    models::{
        AssetCollectionPatch, CollectionSummary, CollectionType, CreateCollection, UpdateCollection,
    },
    validated_asset_ids, Library,
};

/// One summary row per collection. The two per-collection asset subqueries (fallback cover and
/// asset count) use `CROSS JOIN`, which SQLite documents as a fixed join order: the
/// collection's `collection_assets` rows drive and each asset is probed by id. With a plain
/// `JOIN` and no `sqlite_stat1`, the planner walks every normal asset through
/// `assets_by_trash_age` for every collection (measured: 343 collections x 9,147 assets,
/// 31 M VM steps, ~350 ms release). The gate is
/// `list_collections_vm_steps_stay_proportional_to_memberships`.
pub(crate) const COLLECTION_SUMMARY_SQL: &str = "SELECT
    collection.id,
    collection.name,
    collection.description,
    collection.type,
    COALESCE(
        CASE WHEN EXISTS (
            SELECT 1 FROM collection_assets AS explicit_link
            JOIN assets AS explicit_asset ON explicit_asset.id = explicit_link.asset_id
            WHERE explicit_link.collection_id = collection.id
              AND explicit_link.asset_id = collection.cover_asset_id
              AND explicit_asset.status = 'normal'
        ) THEN collection.cover_asset_id END,
        (
            SELECT fallback_link.asset_id
            FROM collection_assets AS fallback_link
            CROSS JOIN assets AS fallback_asset ON fallback_asset.id = fallback_link.asset_id
            WHERE fallback_link.collection_id = collection.id
              AND fallback_asset.status = 'normal'
            ORDER BY fallback_link.added_at, fallback_link.asset_id
            LIMIT 1
        )
    ),
    COALESCE(
        (
            SELECT artwork.id
            FROM collection_work_artworks AS artwork
            WHERE artwork.collection_id = collection.id
              AND artwork.kind = 'cover'
              AND artwork.selected = 1
            LIMIT 1
        ),
        (
            SELECT artwork.id
            FROM collection_volumes AS volume
            JOIN collection_work_artworks AS artwork ON artwork.id = volume.cover_artwork_id
            WHERE volume.collection_id = collection.id
              AND NOT EXISTS (
                  SELECT 1 FROM collection_volume_ranges AS volume_range
                  WHERE volume_range.collection_id = collection.id
                    AND volume_range.restart_numbering=0
                    AND (volume_range.min_volume IS NOT NULL AND volume.volume_number < volume_range.min_volume
                         OR volume_range.max_volume IS NOT NULL AND volume.volume_number > volume_range.max_volume)
              )
            ORDER BY volume.edition_index, volume.sort_order, volume.volume_number, artwork.id
            LIMIT 1
        )
    ),
    (
        SELECT artwork.id
        FROM collection_work_artworks AS artwork
        WHERE artwork.collection_id = collection.id
          AND artwork.kind = 'hero'
          AND artwork.selected = 1
        LIMIT 1
    ),
    (
        SELECT artwork.id
        FROM collection_work_artworks AS artwork
        WHERE artwork.collection_id = collection.id
          AND artwork.kind = 'backdrop'
          AND artwork.selected = 1
        LIMIT 1
    ),
    (
        SELECT COUNT(*)
        FROM collection_assets AS count_link
        CROSS JOIN assets AS count_asset ON count_asset.id = count_link.asset_id
        WHERE count_link.collection_id = collection.id
          AND count_asset.status = 'normal'
    ),
    collection.year,
    collection.original_title,
    collection.runtime_minutes,
    collection.author,
    collection.director,
    collection.developer,
    collection.publisher,
    collection.platforms,
    collection.production_company,
    collection.release_date,
    collection.external_score,
    collection.my_score,
    collection.genres,
    collection.overview,
    collection.showcase,
    collection.showcase_order,
    collection.created_at,
    collection.updated_at,
    (
        SELECT COUNT(*)
        FROM release_watch_events AS release_event
        WHERE release_event.collection_id = collection.id
          AND release_event.read_at IS NULL
    ),
    collection.source_path,
    (SELECT json_group_array(json_extract(season.value, '$.airDate'))
     FROM collection_external_bindings binding,
          json_each(CASE WHEN json_valid(binding.provider_data_json) THEN binding.provider_data_json ELSE '{}' END, '$.series.seasons') season
     WHERE binding.collection_id = collection.id AND binding.provider = 'tmdb'
       AND binding.external_id LIKE 'tv:%' AND json_extract(season.value, '$.seasonNumber') > 0),
    (SELECT min_volume FROM collection_volume_ranges WHERE collection_id = collection.id),
    (SELECT max_volume FROM collection_volume_ranges WHERE collection_id = collection.id),
    (SELECT hide_connection_prompt FROM collection_volume_ranges WHERE collection_id = collection.id),
    (SELECT restart_numbering FROM collection_volume_ranges WHERE collection_id = collection.id)
FROM collections AS collection";

impl Library {
    pub fn connect_igdb_game(
        &self,
        collection_id: &str,
        game_id: i64,
    ) -> Result<CollectionSummary, LibraryError> {
        super::collection_authority::collection_write_status(&*self.connection()?)?;
        let credentials = super::credential::read_igdb_credentials_os()?;
        let game = self.igdb_client().game(&credentials, game_id)?;
        if game.id != game_id {
            return Err(LibraryError::InvalidIgdbIdentity);
        }
        self.connect_fetched_igdb_game(collection_id, game)
    }

    fn connect_fetched_igdb_game(
        &self,
        collection_id: &str,
        game: super::models::IgdbRemoteGame,
    ) -> Result<CollectionSummary, LibraryError> {
        if super::collection_authority::collection_write_status(&*self.connection()?)?.active {
            if self.get_igdb_connection(collection_id)?.is_some() {
                return Err(LibraryError::DuplicateProviderBinding);
            }
            return self.queue_provider_operation(
                collection_id,
                None,
                "game",
                Some(super::igdb_flow::igdb_authority_input(&game)?),
                &[],
                &[],
            );
        }
        if game.id <= 0 {
            return Err(LibraryError::InvalidIgdbIdentity);
        }
        let snapshot: serde_json::Value = serde_json::from_str(&game.snapshot_json)
            .map_err(|_| LibraryError::IgdbInvalidResponse)?;
        if !snapshot.is_object() {
            return Err(LibraryError::IgdbInvalidResponse);
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let collection = collection_by_id(&transaction, collection_id)?;
        if collection.collection_type != CollectionType::Game {
            return Err(LibraryError::InvalidIgdbIdentity);
        }
        let occupied: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM collection_external_bindings WHERE provider = 'igdb' AND (collection_id = ?1 OR external_id = ?2))",
            params![collection_id, game.id.to_string()],
            |row| row.get(0),
        )?;
        if occupied {
            return Err(LibraryError::DuplicateProviderBinding);
        }
        let now = chrono::Utc::now().to_rfc3339();
        // First connection fills missing metadata while retaining the user's work and artwork.
        transaction.execute(
            "UPDATE collections SET
                developer = CASE WHEN developer IS NULL OR TRIM(developer) = '' THEN ?2 ELSE developer END,
                publisher = CASE WHEN publisher IS NULL OR TRIM(publisher) = '' THEN ?3 ELSE publisher END,
                release_date = CASE WHEN release_date IS NULL OR TRIM(release_date) = '' THEN ?4 ELSE release_date END,
                platforms = CASE WHEN platforms IS NULL OR TRIM(platforms) = '' THEN NULLIF(?5, '') ELSE platforms END,
                genres = CASE WHEN genres IS NULL OR TRIM(genres) = '' THEN NULLIF(?6, '') ELSE genres END,
                overview = CASE WHEN overview IS NULL OR TRIM(overview) = '' THEN ?7 ELSE overview END,
                updated_at = ?8 WHERE id = ?1",
            params![
                collection_id,
                game.developer,
                game.publisher,
                game.release_date,
                game.platforms.join(" · "),
                game.genres.join(" · "),
                game.summary,
                now,
            ],
        )?;
        super::external_binding::upsert_external_binding(
            &transaction,
            collection_id,
            super::models::ExternalBindingInput {
                provider: "igdb".into(),
                external_id: game.id.to_string(),
                provider_config_json: None,
                provider_data_json: Some(game.snapshot_json),
                last_synced_at: Some(now.clone()),
            },
            &now,
        )?;
        let summary = collection_by_id(&transaction, collection_id)?;
        transaction.commit()?;
        Ok(summary)
    }

    pub fn list_collections(&self) -> Result<Vec<CollectionSummary>, LibraryError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(&list_collections_sql())?;
        let entries = statement
            .query_map([], collection_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn get_collection(&self, id: &str) -> Result<CollectionSummary, LibraryError> {
        let connection = self.connection()?;
        collection_by_id(&connection, id)
    }

    pub fn create_collection(
        &self,
        request: CreateCollection,
    ) -> Result<CollectionSummary, LibraryError> {
        let name = normalized_name(request.name)?;
        let description = normalized_description(request.description)?;
        let type_str = collection_type_str(request.collection_type);
        let id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        if authority.active && collection_name_held_by_trash(&transaction, type_str, &name)? {
            return Err(LibraryError::CollectionNameInTrash);
        }
        transaction
            .execute(
                "INSERT INTO collections (
                    id, name, description, type, cover_asset_id,
                    year, original_title, runtime_minutes, author, director, developer, production_company, release_date,
                    external_score, my_score, showcase_order,
                    genres, overview, showcase, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, NULL,
                    NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                    NULL, NULL, NULL, 0, ?5, ?5)",
                params![id, name, description, type_str, now],
            )
            .map_err(map_duplicate_name)?;
        if authority.active {
            enqueue_collection_command(
                &transaction,
                &authority,
                "createWork",
                &id,
                serde_json::json!({"workId":id,"type":type_str,"name":name,"legacyKind":null,"fields":{"description":description},"binding":null}),
            )?;
        }
        let summary = collection_by_id(&transaction, &id)?;
        transaction.commit()?;
        Ok(summary)
    }

    pub fn update_collection(
        &self,
        id: &str,
        request: UpdateCollection,
    ) -> Result<CollectionSummary, LibraryError> {
        let name = normalized_name(request.name)?;
        let description = normalized_description(request.description)?;
        let type_str = collection_type_str(request.collection_type);
        let original_title = normalized_optional_text(request.original_title);
        let runtime_minutes = validated_movie_runtime(request.runtime_minutes)?;
        let author = normalized_optional_text(request.author);
        let director = normalized_optional_text(request.director);
        let developer = normalized_optional_text(request.developer);
        let production_company = normalized_optional_text(request.production_company);
        let release_date = normalized_release_date(request.release_date)?;
        let my_score = validated_personal_rating(request.my_score)?;
        // Write a personal field only when the user changed it in the dialog; an unchanged
        // field keeps the stored value, which a mobile edit may have changed meanwhile.
        let (write_description, write_score) = match &request.personal_base {
            Some(base) => (
                description
                    != base
                        .description
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_owned),
                my_score != base.my_score,
            ),
            None => (true, true),
        };
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        let mut before = editable_work(&transaction, id)?;
        let current_type: Option<String> = transaction
            .query_row("SELECT type FROM collections WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?;
        if authority.active && current_type.as_deref() != Some(type_str) {
            return Err(LibraryError::CollectionAuthorityTypeChangeUnavailable);
        }
        if authority.active && collection_name_held_by_trash(&transaction, type_str, &name)? {
            return Err(LibraryError::CollectionNameInTrash);
        }
        if let Some(base) = request.personal_base.as_ref().filter(|_| authority.active) {
            if write_description {
                before["description"] =
                    serde_json::json!(normalized_description(base.description.clone())?);
            }
            if write_score {
                before["myScore"] = serde_json::json!(base.my_score);
            }
        }
        if current_type
            .as_deref()
            .is_some_and(|current| (current == "av") != (type_str == "av"))
        {
            return Err(LibraryError::InvalidCollectionType);
        }
        let changed = transaction
            .execute(
                "UPDATE collections
                 SET name = ?1, description = CASE WHEN ?18 THEN ?2 ELSE description END, type = ?3,
                     year = ?4, original_title = ?5, runtime_minutes = ?6,
                     author = ?7, director = ?8, developer = ?9,
                     publisher = ?10, platforms = ?11,
                     production_company = ?12, release_date = ?13,
                     external_score = ?14, my_score = CASE WHEN ?19 THEN ?15 ELSE my_score END,
                     showcase_order = CASE
                         WHEN showcase = 1 AND type <> ?3 THEN (
                             SELECT COALESCE(MAX(other.showcase_order) + 1, 0)
                             FROM collections AS other
                            WHERE other.type = ?3
                              AND other.id <> ?17
                              AND (other.legacy_kind IS NULL OR other.legacy_kind <> 'gacha')
                         )
                         ELSE showcase_order
                     END,
                     updated_at = ?16
                  WHERE id = ?17",
                params![
                    name,
                    description,
                    type_str,
                    request.year,
                    original_title,
                    runtime_minutes,
                    author,
                    director,
                    developer,
                    normalized_optional_text(request.publisher),
                    normalized_optional_text(request.platforms),
                    production_company,
                    release_date,
                    request.external_score,
                    my_score,
                    chrono::Utc::now().to_rfc3339(),
                    id,
                    write_description,
                    write_score,
                ],
            )
            .map_err(map_duplicate_name)?;
        if changed == 0 {
            return Err(LibraryError::CollectionNotFound);
        }
        enqueue_work_changes(&transaction, &authority, id, &before)?;
        let summary = collection_by_id(&transaction, id)?;
        transaction.commit()?;
        Ok(summary)
    }

    #[cfg(test)]
    pub fn delete_collection(&self, id: &str) -> Result<(), LibraryError> {
        self.delete_collection_checked(id, None)
    }

    // A native Trash confirmation must not fall through to legacy permanent deletion.
    pub(super) fn delete_collection_checked(
        &self,
        id: &str,
        confirmed_name: Option<&str>,
    ) -> Result<(), LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        require_collection(&transaction, id)?;
        if let Some(name) = confirmed_name {
            if !authority.active {
                return Err(LibraryError::CollectionAuthorityOperationUnavailable);
            }
            if collection_by_id(&transaction, id)?.name != name {
                return Err(LibraryError::CloudObjectKeyConflict);
            }
        }
        if authority.active {
            let revision = predicted_collection_revision(
                &transaction,
                "works",
                &serde_json::json!([id]).to_string(),
            )?;
            enqueue_collection_command(
                &transaction,
                &authority,
                "deleteWork",
                id,
                serde_json::json!({"workId":id,"expectedRevision":revision}),
            )?;
            optimistic_collection_trash(&transaction, id)?;
            transaction.commit()?;
            return Ok(());
        }
        let changed = transaction.execute("DELETE FROM collections WHERE id = ?1", [id])?;
        if changed == 0 {
            return Err(LibraryError::CollectionNotFound);
        }
        transaction.commit()?;
        drop(connection);
        self.cleanup_collection_thumbnail_cache(id)?;
        // The delete is committed; a file that cannot be removed now is retried on the
        // next library open instead of reporting a failed delete.
        if let Err(error) = self.cleanup_unreferenced_work_artwork() {
            eprintln!("work artwork cleanup skipped: {error}");
        }
        Ok(())
    }

    fn cleanup_collection_thumbnail_cache(&self, collection_id: &str) -> Result<(), LibraryError> {
        let path = self
            .root()
            .join("collection-thumbnails")
            .join(collection_id);
        match std::fs::remove_dir_all(&path) {
            Ok(()) => Ok(()),
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(LibraryError::WriteCollectionThumbnail { path, source }),
        }
    }

    pub fn set_collection_cover(
        &self,
        collection_id: &str,
        asset_id: Option<&str>,
    ) -> Result<CollectionSummary, LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        let before = editable_work(&transaction, collection_id)?;
        require_collection(&transaction, collection_id)?;
        if let Some(asset_id) = asset_id {
            let valid: bool = transaction.query_row(
                "SELECT EXISTS (
                    SELECT 1 FROM collection_assets AS link
                    JOIN assets AS asset ON asset.id = link.asset_id
                    WHERE link.collection_id = ?1 AND link.asset_id = ?2
                      AND asset.status = 'normal'
                 )",
                params![collection_id, asset_id],
                |row| row.get(0),
            )?;
            if !valid {
                return Err(LibraryError::CollectionCoverNotMember);
            }
        }
        transaction.execute(
            "UPDATE collections SET cover_asset_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![asset_id, chrono::Utc::now().to_rfc3339(), collection_id],
        )?;
        enqueue_work_changes(&transaction, &authority, collection_id, &before)?;
        let summary = collection_by_id(&transaction, collection_id)?;
        transaction.commit()?;
        Ok(summary)
    }

    pub fn set_collection_showcase(
        &self,
        collection_id: &str,
        showcase: bool,
    ) -> Result<CollectionSummary, LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        let before = editable_work(&transaction, collection_id)?;
        require_collection(&transaction, collection_id)?;
        let changed = transaction.execute(
            "UPDATE collections
             SET showcase = ?1,
                 showcase_order = CASE
                     WHEN ?1 = 0 THEN NULL
                     WHEN showcase = 1 AND showcase_order IS NOT NULL THEN showcase_order
                     ELSE (
                         SELECT COALESCE(MAX(other.showcase_order) + 1, 0)
                         FROM collections AS other
                         WHERE other.type = collections.type
                           AND other.id <> collections.id
                           AND (other.legacy_kind IS NULL OR other.legacy_kind <> 'gacha')
                     )
                 END,
                 updated_at = ?2
             WHERE id = ?3",
            params![
                if showcase { 1 } else { 0 },
                chrono::Utc::now().to_rfc3339(),
                collection_id
            ],
        )?;
        if changed == 0 {
            return Err(LibraryError::CollectionNotFound);
        }
        enqueue_work_changes(&transaction, &authority, collection_id, &before)?;
        let summary = collection_by_id(&transaction, collection_id)?;
        transaction.commit()?;
        Ok(summary)
    }

    #[cfg(test)]
    pub fn set_collection_showcase_order(
        &self,
        collection_type: CollectionType,
        work_ids: Vec<String>,
    ) -> Result<(), LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        let kind = collection_type_str(collection_type);
        let current = transaction.prepare("SELECT id FROM collections WHERE type=?1 AND showcase=1 AND (legacy_kind IS NULL OR legacy_kind<>'gacha') ORDER BY showcase_order IS NULL,showcase_order,name COLLATE NOCASE,id")?.query_map([kind],|r|r.get::<_,String>(0))?.collect::<Result<Vec<_>,_>>()?;
        let desired: BTreeSet<_> = work_ids.iter().collect();
        if desired.len() != work_ids.len() || desired != current.iter().collect() {
            return Err(LibraryError::InvalidCollectionMetadata);
        }
        if current != work_ids {
            for (order, work) in work_ids.iter().enumerate() {
                transaction.execute(
                    "UPDATE collections SET showcase_order=?2,updated_at=?3 WHERE id=?1",
                    params![work, order as i64, chrono::Utc::now().to_rfc3339()],
                )?;
            }
            if authority.active {
                enqueue_collection_command(
                    &transaction,
                    &authority,
                    "setShowcaseOrder",
                    kind,
                    serde_json::json!({"type":kind,"workIds":work_ids}),
                )?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn patch_asset_collections(&self, patch: AssetCollectionPatch) -> Result<(), LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let authority = collection_write_status(&transaction)?;
        let asset_ids = validated_asset_ids(&transaction, &patch.asset_ids)?;
        let add_ids: BTreeSet<_> = patch
            .add_collection_ids
            .iter()
            .map(String::as_str)
            .collect();
        let remove_ids: BTreeSet<_> = patch
            .remove_collection_ids
            .iter()
            .map(String::as_str)
            .collect();
        for collection_id in add_ids.iter().chain(remove_ids.iter()) {
            require_collection(&transaction, collection_id)?;
        }
        let now = chrono::Utc::now().to_rfc3339();
        for asset_id in asset_ids {
            for collection_id in &remove_ids {
                let before = editable_work(&transaction, collection_id)?;
                let member: bool = transaction.query_row("SELECT EXISTS(SELECT 1 FROM collection_assets WHERE collection_id=?1 AND asset_id=?2)",params![collection_id,asset_id],|r|r.get(0))?;
                transaction.execute(
                    "UPDATE collections
                     SET cover_asset_id = NULL, updated_at = ?1
                     WHERE id = ?2 AND cover_asset_id = ?3",
                    params![now, collection_id, asset_id],
                )?;
                transaction.execute(
                    "DELETE FROM collection_assets
                     WHERE asset_id = ?1 AND collection_id = ?2",
                    params![asset_id, collection_id],
                )?;
                enqueue_work_changes(&transaction, &authority, collection_id, &before)?;
                if authority.active && member {
                    let entity_key = serde_json::json!([collection_id, asset_id]).to_string();
                    let revision =
                        predicted_collection_revision(&transaction, "memberships", &entity_key)?;
                    enqueue_collection_command(
                        &transaction,
                        &authority,
                        "setMembership",
                        &entity_key,
                        serde_json::json!({"workId":collection_id,"assetId":asset_id,"desiredState":false,"expectedRevision":revision}),
                    )?;
                }
            }
            for collection_id in &add_ids {
                let changed = transaction.execute(
                    "INSERT OR IGNORE INTO collection_assets (collection_id, asset_id, added_at)
                     VALUES (?1, ?2, ?3)",
                    params![collection_id, asset_id, now],
                )?;
                if authority.active && changed > 0 {
                    let entity_key = serde_json::json!([collection_id, asset_id]).to_string();
                    let revision =
                        predicted_collection_revision(&transaction, "memberships", &entity_key)?;
                    enqueue_collection_command(
                        &transaction,
                        &authority,
                        "setMembership",
                        &entity_key,
                        serde_json::json!({"workId":collection_id,"assetId":asset_id,"desiredState":true,"expectedRevision":revision}),
                    )?;
                }
            }
        }
        for collection_id in add_ids.iter().chain(remove_ids.iter()) {
            transaction.execute(
                "UPDATE collections SET updated_at = ?1 WHERE id = ?2",
                params![now, collection_id],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn get_asset_collections(&self, asset_id: &str) -> Result<Vec<String>, LibraryError> {
        let connection = self.connection()?;
        validated_asset_ids(&connection, &[asset_id.to_owned()])?;
        let mut statement = connection.prepare(
            "SELECT collection.id
             FROM collections AS collection
             JOIN collection_assets AS link ON link.collection_id = collection.id
             WHERE link.asset_id = ?1
             ORDER BY collection.name COLLATE NOCASE, collection.id",
        )?;
        let ids = statement
            .query_map([asset_id], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ids)
    }
}

pub(crate) fn normalized_name(name: String) -> Result<String, LibraryError> {
    // Python str.strip(), used by the server, also strips these four C0 separators.
    let name = name
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}'))
        .to_owned();
    if name.is_empty() {
        return Err(LibraryError::EmptyCollectionName);
    }
    if name.chars().count() > 120 {
        return Err(LibraryError::CollectionNameTooLong);
    }
    Ok(name)
}

pub(crate) fn normalized_description(
    description: Option<String>,
) -> Result<Option<String>, LibraryError> {
    let description = description
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if description
        .as_ref()
        .is_some_and(|value| value.chars().count() > 2000)
    {
        return Err(LibraryError::CollectionDescriptionTooLong);
    }
    Ok(description)
}

fn normalized_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn normalized_release_date(value: Option<String>) -> Result<Option<String>, LibraryError> {
    let value = normalized_optional_text(value);
    if value.as_ref().is_some_and(|value| {
        let bytes = value.as_bytes();
        bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || bytes
                .iter()
                .enumerate()
                .any(|(index, byte)| (index != 4 && index != 7) && !byte.is_ascii_digit())
            || chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").is_err()
    }) {
        return Err(LibraryError::InvalidCollectionReleaseDate);
    }
    Ok(value)
}

impl Library {
    pub(crate) fn normalize_showcase_orders(&self) -> Result<(), LibraryError> {
        let connection = self.connection()?;
        // The server owns showcase order once the Collections authority is active.
        if super::collection_authority::collection_authority_active(&connection)? {
            return Ok(());
        }
        connection.execute(
            "UPDATE collections
         SET showcase_order = NULL
         WHERE showcase = 1
           AND (legacy_kind IS NOT NULL AND legacy_kind = 'gacha')",
            [],
        )?;
        connection.execute(
            "WITH ranked AS (
                 SELECT id,
                        ROW_NUMBER() OVER (
                            PARTITION BY type
                            ORDER BY
                                CASE WHEN showcase_order IS NULL THEN 1 ELSE 0 END,
                                showcase_order,
                                created_at,
                                id
                        ) - 1 AS normalized_order
                 FROM collections
                 WHERE showcase = 1
                   AND (legacy_kind IS NULL OR legacy_kind <> 'gacha')
             )
             UPDATE collections
             SET showcase_order = (
                 SELECT normalized_order
                 FROM ranked
                 WHERE ranked.id = collections.id
             )
             WHERE id IN (SELECT id FROM ranked)",
            [],
        )?;
        Ok(())
    }
}

pub(crate) fn validated_personal_rating(value: Option<f64>) -> Result<Option<f64>, LibraryError> {
    if value.is_some_and(|value| {
        !value.is_finite() || !(0.0..=5.0).contains(&value) || (value * 2.0).fract() != 0.0
    }) {
        return Err(LibraryError::InvalidPersonalRating);
    }
    Ok(value)
}

fn validated_movie_runtime(value: Option<i64>) -> Result<Option<i64>, LibraryError> {
    if value.is_some_and(|minutes| minutes <= 0) {
        return Err(LibraryError::InvalidMovieRuntime);
    }
    Ok(value)
}

pub(crate) fn require_collection(connection: &Connection, id: &str) -> Result<(), LibraryError> {
    let exists: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM collections WHERE id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(LibraryError::CollectionNotFound)
    }
}

fn list_collections_sql() -> String {
    format!(
        "{COLLECTION_SUMMARY_SQL}
         WHERE collection.legacy_kind IS NULL OR collection.legacy_kind <> 'gacha'
         ORDER BY collection.updated_at DESC, collection.id DESC"
    )
}

pub(crate) fn collection_by_id(
    connection: &Connection,
    id: &str,
) -> Result<CollectionSummary, LibraryError> {
    let sql = format!("{COLLECTION_SUMMARY_SQL} WHERE collection.id = ?1");
    connection
        .query_row(&sql, [id], collection_from_row)
        .optional()?
        .ok_or(LibraryError::CollectionNotFound)
}

pub(crate) fn collection_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CollectionSummary> {
    let type_str: String = row.get(3)?;
    let collection_type = match type_str.as_str() {
        "game" => CollectionType::Game,
        "movie" => CollectionType::Movie,
        "av" => CollectionType::Av,
        _ => CollectionType::Manga,
    };
    let showcase_int: i64 = row.get(23)?;
    Ok(CollectionSummary {
        skipped_provider_artwork: vec![],
        season_date_range: season_date_range(&row.get::<_, String>(29)?),
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        collection_type,
        cover_asset_id: row.get(4)?,
        selected_work_artwork_id: row.get(5)?,
        selected_hero_artwork_id: row.get(6)?,
        selected_backdrop_artwork_id: row.get(7)?,
        asset_count: u64::try_from(row.get::<_, i64>(8)?).unwrap_or(0),
        unread_release_count: u64::try_from(row.get::<_, i64>(27)?).unwrap_or(0),
        year: row.get(9)?,
        original_title: row.get(10)?,
        runtime_minutes: row.get(11)?,
        author: row.get(12)?,
        director: row.get(13)?,
        developer: row.get(14)?,
        publisher: row.get(15)?,
        platforms: row.get(16)?,
        production_company: row.get(17)?,
        release_date: row.get(18)?,
        external_score: row.get(19)?,
        my_score: row.get(20)?,
        genres: row.get(21)?,
        overview: row.get(22)?,
        showcase: showcase_int != 0,
        showcase_order: row.get(24)?,
        created_at: row.get(25)?,
        updated_at: row.get(26)?,
        source_path: row.get(28)?,
        min_volume: row.get(30)?,
        max_volume: row.get(31)?,
        hide_connection_prompt: row.get::<_, Option<i64>>(32)?.unwrap_or(0) != 0,
        restart_numbering: row.get::<_, Option<i64>>(33)?.unwrap_or(0) != 0,
    })
}

fn season_date_range(json: &str) -> Option<[String; 2]> {
    let dates: Vec<Option<String>> = serde_json::from_str(json).ok()?;
    let mut dates: Vec<_> = dates
        .into_iter()
        .flatten()
        .filter_map(|date| chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").ok())
        .collect();
    dates.sort();
    Some([dates.first()?.to_string(), dates.last()?.to_string()])
}

pub(crate) fn collection_type_str(collection_type: CollectionType) -> &'static str {
    match collection_type {
        CollectionType::Game => "game",
        CollectionType::Manga => "manga",
        CollectionType::Movie => "movie",
        CollectionType::Av => "av",
    }
}

pub(crate) fn map_duplicate_name(error: rusqlite::Error) -> LibraryError {
    match error {
        rusqlite::Error::SqliteFailure(error, _)
            if error.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            LibraryError::DuplicateCollectionName
        }
        error => error.into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn collection_authority_igdb_connect_queues_binding_then_snapshot() {
        use super::super::collection_authority::tests::{provider_commands, provider_fixture};
        let (_temp, library, id) = provider_fixture("game", None, "42", serde_json::json!({}));
        let mut game: crate::library::models::IgdbRemoteGame = serde_json::from_value(serde_json::json!({"id":42,"name":"Game","summary":null,"releaseDate":null,"genres":[],"platforms":[],"developer":null,"publisher":null,"cover":null,"artworks":[],"screenshots":[],"snapshotJson":"{\"id\":42,\"developer\":\"Studio\"}"})).unwrap();
        library
            .connect_fetched_igdb_game(&id, game.clone())
            .unwrap();
        let commands = provider_commands(&library);
        assert_eq!(
            commands
                .iter()
                .map(|v| v["commandType"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["bindProvider", "applyProviderSnapshot"]
        );
        assert_eq!(commands[1]["values"]["developer"], "Studio");
        assert_eq!(library.get_collection(&id).unwrap().developer.as_deref(), Some("Studio"));
        // The existing dialog immediately requests artwork before a bind receipt.
        game.cover = Some(crate::library::models::IgdbImageRef {
            image_id: "cover".into(),
            width: None,
            height: None,
        });
        library
            .replace_fetched_igdb_game_artwork(
                crate::library::models::IgdbArtworkReplaceRequest {
                    collection_id: id,
                    cover: crate::library::models::IgdbArtworkDecision::Select {
                        image_id: "cover".into(),
                    },
                    hero: crate::library::models::IgdbArtworkDecision::Keep,
                },
                game,
                Some(&super::super::collection_authority::tests::provider_png()),
                None,
            )
            .unwrap();
        let commands = provider_commands(&library);
        assert_eq!(commands[2]["commandType"], "addArtwork");
        assert_eq!(commands[3]["commandType"], "selectArtwork");
    }
    fn igdb_game(id: i64) -> crate::library::models::IgdbRemoteGame {
        crate::library::models::IgdbRemoteGame {
            id,
            name: "Remote title".into(),
            summary: Some("Remote overview".into()),
            release_date: Some("2026-10-05".into()),
            genres: vec!["Action".into()],
            platforms: vec!["PC".into()],
            developer: Some("Remote developer".into()),
            publisher: Some("Remote publisher".into()),
            cover: None,
            artworks: vec![],
            screenshots: vec![],
            snapshot_json: format!("{{\"id\":{id},\"name\":\"Remote title\"}}"),
        }
    }

    #[test]
    fn igdb_connection_preserves_local_work_and_fills_missing_metadata() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let item = library
            .create_collection(CreateCollection {
                name: "My title".into(),
                description: Some("My memo".into()),
                collection_type: CollectionType::Game,
            })
            .unwrap();
        library.connection().unwrap().execute("UPDATE collections SET developer = 'My developer', my_score = 4, showcase = 1 WHERE id = ?1", [&item.id]).unwrap();
        let linked = library
            .connect_fetched_igdb_game(&item.id, igdb_game(17))
            .unwrap();
        assert_eq!(linked.id, item.id);
        assert_eq!(linked.name, "My title");
        assert_eq!(linked.description.as_deref(), Some("My memo"));
        assert_eq!(linked.developer.as_deref(), Some("My developer"));
        assert_eq!(linked.publisher.as_deref(), Some("Remote publisher"));
        assert_eq!(linked.platforms.as_deref(), Some("PC"));
        assert_eq!(linked.my_score, Some(4.0));
        assert!(linked.showcase);
        assert_eq!(
            library
                .get_igdb_connection(&item.id)
                .unwrap()
                .unwrap()
                .game_id,
            17
        );
        assert_eq!(library.list_collections().unwrap().len(), 1);
    }

    #[test]
    fn igdb_connection_rejects_duplicates_and_non_games_without_mutation() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let create = |name: &str, collection_type| {
            library
                .create_collection(CreateCollection {
                    name: name.into(),
                    description: None,
                    collection_type,
                })
                .unwrap()
        };
        let first = create("First", CollectionType::Game);
        let second = create("Second", CollectionType::Game);
        let movie = create("Movie", CollectionType::Movie);
        library
            .connect_fetched_igdb_game(&first.id, igdb_game(17))
            .unwrap();
        for (id, game_id, duplicate) in [
            (&second.id, 17, true),
            (&first.id, 18, true),
            (&movie.id, 19, false),
        ] {
            let error = library
                .connect_fetched_igdb_game(id, igdb_game(game_id))
                .unwrap_err();
            assert!(if duplicate {
                matches!(error, LibraryError::DuplicateProviderBinding)
            } else {
                matches!(error, LibraryError::InvalidIgdbIdentity)
            });
        }
        assert_eq!(library.get_collection(&second.id).unwrap(), second);
        assert_eq!(library.get_collection(&movie.id).unwrap(), movie);
        assert_eq!(
            library
                .get_igdb_connection(&first.id)
                .unwrap()
                .unwrap()
                .game_id,
            17
        );
        assert!(library.get_igdb_connection(&second.id).unwrap().is_none());
    }

    #[test]
    fn series_card_dates_use_regular_season_premieres_from_cached_binding() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let item = library
            .create_collection(CreateCollection {
                name: "Series".into(),
                description: None,
                collection_type: CollectionType::Movie,
            })
            .unwrap();
        let snapshot = serde_json::json!({"series":{"seasons":[
            {"seasonNumber":0,"airDate":"2010-01-01"},
            {"seasonNumber":3,"airDate":null},
            {"seasonNumber":2,"airDate":"2024-05-05"},
            {"seasonNumber":1,"airDate":"2016-01-14"},
            {"seasonNumber":4,"airDate":"2025-02-30"}
        ]}})
        .to_string();
        for (identity, expected) in [
            (
                "tv:42",
                Some(["2016-01-14".to_string(), "2024-05-05".to_string()]),
            ),
            ("42", None),
        ] {
            library
                .upsert_collection_external_binding(
                    &item.id,
                    ExternalBindingInput {
                        provider: "tmdb".into(),
                        external_id: identity.into(),
                        provider_config_json: None,
                        provider_data_json: Some(snapshot.clone()),
                        last_synced_at: None,
                    },
                )
                .unwrap();
            assert_eq!(
                library.list_collections().unwrap()[0].season_date_range,
                expected
            );
        }
    }
    use std::io::Cursor;

    use image::{DynamicImage, ImageFormat};

    use crate::library::{
        error::LibraryError,
        models::{
            AssetCollectionPatch, CollectionSummary, CollectionType, CreateCollection,
            ExternalBindingInput, UpdateCollection,
        },
        Library,
    };

    #[test]
    fn list_collections_hides_only_proven_legacy_gacha() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let game = library
            .create_collection(CreateCollection {
                name: "Visible Game".into(),
                description: None,
                collection_type: CollectionType::Game,
            })
            .unwrap();
        let gacha = library
            .create_collection(CreateCollection {
                name: "Hidden Gacha".into(),
                description: None,
                collection_type: CollectionType::Game,
            })
            .unwrap();
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE collections SET legacy_kind = 'gacha' WHERE id = ?1",
                [&gacha.id],
            )
            .unwrap();

        assert_eq!(library.get_collection(&gacha.id).unwrap().id, gacha.id);
        assert_eq!(
            library
                .list_collections()
                .unwrap()
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            vec![game.id.as_str()]
        );
    }

    #[test]
    fn creates_updates_lists_and_deletes_collection_without_deleting_assets() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_asset(&library, "asset-1", "normal");

        let created = library
            .create_collection(CreateCollection {
                name: "  Reference  ".into(),
                description: Some("  Covers and poses  ".into()),
                collection_type: CollectionType::Manga,
            })
            .unwrap();
        assert_eq!(created.name, "Reference");
        assert_eq!(created.description.as_deref(), Some("Covers and poses"));
        assert_eq!(created.asset_count, 0);
        assert_eq!(created.cover_asset_id, None);

        let updated = library
            .update_collection(
                &created.id,
                UpdateCollection {
                    name: "Inspiration".into(),
                    description: Some("   ".into()),
                    collection_type: CollectionType::Manga,
                    year: None,
                    original_title: None,
                    runtime_minutes: None,
                    author: None,
                    director: None,
                    developer: None,
                    publisher: None,
                    platforms: None,
                    production_company: None,
                    release_date: None,
                    external_score: None,
                    my_score: None,
                    personal_base: None,
                },
            )
            .unwrap();
        assert_eq!(updated.name, "Inspiration");
        assert_eq!(updated.description, None);
        assert_eq!(library.list_collections().unwrap(), vec![updated.clone()]);

        library.delete_collection(&created.id).unwrap();
        assert!(library.list_collections().unwrap().is_empty());
        assert_eq!(
            library
                .connection()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM assets", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn delete_collection_removes_work_artwork_and_collection_thumbnail_cache() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collection = library
            .create_collection(CreateCollection {
                name: "Dungeon Meshi".into(),
                description: None,
                collection_type: CollectionType::Manga,
            })
            .unwrap();
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(12, 18)
            .write_to(&mut bytes, ImageFormat::Png)
            .unwrap();
        let prepared = library
            .prepare_work_artwork(&collection.id, &bytes.into_inner())
            .unwrap();
        let original = library.root().join(&prepared.relative_path);
        let thumbnail = library.root().join(format!(
            "work-artwork-thumbnails/{}/{}.webp",
            collection.id, prepared.id
        ));
        {
            let mut connection = library.connection().unwrap();
            let transaction = connection.transaction().unwrap();
            Library::select_work_artwork_in_transaction(
                &transaction,
                &collection.id,
                "mangadex",
                "cover-1",
                Some("ja"),
                &prepared,
            )
            .unwrap();
            transaction.commit().unwrap();
        }
        prepared.commit();
        let collection_thumbnail_dir = library
            .root()
            .join("collection-thumbnails")
            .join(&collection.id);
        std::fs::create_dir_all(&collection_thumbnail_dir).unwrap();
        std::fs::write(collection_thumbnail_dir.join("cached.webp"), b"thumbnail").unwrap();

        library.delete_collection(&collection.id).unwrap();

        assert!(!original.exists());
        assert!(!thumbnail.exists());
        assert!(!collection_thumbnail_dir.exists());
    }

    #[test]
    fn validates_names_descriptions_and_duplicate_names() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        library
            .create_collection(CreateCollection {
                name: "Reference".into(),
                description: None,
                collection_type: CollectionType::Manga,
            })
            .unwrap();

        for name in ["", "   "] {
            assert!(matches!(
                library.create_collection(CreateCollection {
                    name: name.into(),
                    description: None,
                    collection_type: CollectionType::Manga,
                }),
                Err(LibraryError::EmptyCollectionName)
            ));
        }
        assert!(matches!(
            library.create_collection(CreateCollection {
                name: "R".repeat(121),
                description: None,
                collection_type: CollectionType::Manga,
            }),
            Err(LibraryError::CollectionNameTooLong)
        ));
        assert!(matches!(
            library.create_collection(CreateCollection {
                name: "reference".into(),
                description: None,
                collection_type: CollectionType::Manga,
            }),
            Err(LibraryError::DuplicateCollectionName)
        ));
        assert!(matches!(
            library.create_collection(CreateCollection {
                name: "Other".into(),
                description: Some("x".repeat(2001)),
                collection_type: CollectionType::Manga,
            }),
            Err(LibraryError::CollectionDescriptionTooLong)
        ));
    }

    #[test]
    fn membership_is_many_to_many_idempotent_and_controls_cover() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_asset(&library, "asset-1", "normal");
        insert_asset(&library, "asset-2", "normal");
        let first = create(&library, "First");
        let second = create(&library, "Second");

        library
            .patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["asset-1".into(), "asset-1".into()],
                add_collection_ids: vec![first.id.clone(), first.id.clone(), second.id.clone()],
                remove_collection_ids: vec![],
            })
            .unwrap();
        library
            .patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["asset-2".into()],
                add_collection_ids: vec![first.id.clone()],
                remove_collection_ids: vec![],
            })
            .unwrap();

        assert_eq!(
            library.get_asset_collections("asset-1").unwrap(),
            vec![first.id.clone(), second.id.clone()]
        );
        let listed = library.list_collections().unwrap();
        assert_eq!(
            listed
                .iter()
                .find(|item| item.id == first.id)
                .unwrap()
                .asset_count,
            2
        );
        assert_eq!(
            listed
                .iter()
                .find(|item| item.id == second.id)
                .unwrap()
                .asset_count,
            1
        );

        library
            .set_collection_cover(&first.id, Some("asset-2"))
            .unwrap();
        assert_eq!(
            library
                .get_collection(&first.id)
                .unwrap()
                .cover_asset_id
                .as_deref(),
            Some("asset-2")
        );
        assert!(matches!(
            library.set_collection_cover(&second.id, Some("asset-2")),
            Err(LibraryError::CollectionCoverNotMember)
        ));

        library
            .patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["asset-2".into()],
                add_collection_ids: vec![],
                remove_collection_ids: vec![first.id.clone()],
            })
            .unwrap();
        let after_remove = library.get_collection(&first.id).unwrap();
        assert_eq!(after_remove.asset_count, 1);
        assert_eq!(after_remove.cover_asset_id.as_deref(), Some("asset-1"));
    }

    #[test]
    fn rejects_missing_references_and_non_normal_cover() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_asset(&library, "trash-asset", "trash");
        let collection = create(&library, "Reference");

        assert!(matches!(
            library.patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["missing".into()],
                add_collection_ids: vec![collection.id.clone()],
                remove_collection_ids: vec![],
            }),
            Err(LibraryError::AssetNotFound)
        ));
        assert!(matches!(
            library.patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["trash-asset".into()],
                add_collection_ids: vec!["missing".into()],
                remove_collection_ids: vec![],
            }),
            Err(LibraryError::CollectionNotFound)
        ));
        assert!(matches!(
            library.set_collection_cover(&collection.id, Some("trash-asset")),
            Err(LibraryError::CollectionCoverNotMember)
        ));
    }

    #[test]
    fn permanent_asset_delete_cascades_membership_and_clears_cover() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        insert_asset(&library, "asset-1", "normal");
        let collection = create(&library, "Reference");
        library
            .patch_asset_collections(AssetCollectionPatch {
                asset_ids: vec!["asset-1".into()],
                add_collection_ids: vec![collection.id.clone()],
                remove_collection_ids: vec![],
            })
            .unwrap();
        library
            .set_collection_cover(&collection.id, Some("asset-1"))
            .unwrap();

        library
            .connection()
            .unwrap()
            .execute("DELETE FROM assets WHERE id = 'asset-1'", [])
            .unwrap();

        let after = library.get_collection(&collection.id).unwrap();
        assert_eq!(after.asset_count, 0);
        assert_eq!(after.cover_asset_id, None);
        assert_eq!(
            library
                .connection()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM collection_assets", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );
    }

    #[test]
    fn update_collection_persists_typed_metadata_and_showcase() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let created = library
            .create_collection(CreateCollection {
                name: "Astral Chain".into(),
                description: None,
                collection_type: CollectionType::Game,
            })
            .unwrap();
        assert_eq!(created.collection_type, CollectionType::Game);
        assert!(!created.showcase);

        let updated = library
            .update_collection(
                &created.id,
                UpdateCollection {
                    name: "Astral Chain".into(),
                    description: Some("액션 게임".into()),
                    collection_type: CollectionType::Game,
                    year: Some(2019),
                    original_title: None,
                    runtime_minutes: None,
                    author: Some("PlatinumGames".into()),
                    director: None,
                    developer: None,
                    publisher: None,
                    platforms: None,
                    production_company: None,
                    release_date: None,
                    external_score: Some(87),
                    my_score: Some(4.5),
                    personal_base: None,
                },
            )
            .unwrap();
        assert_eq!(updated.year, Some(2019));
        assert_eq!(updated.author.as_deref(), Some("PlatinumGames"));
        assert_eq!(updated.external_score, Some(87));

        let showcased = library.set_collection_showcase(&created.id, true).unwrap();
        assert!(showcased.showcase);
        assert!(library.list_collections().unwrap()[0].showcase);
    }

    #[test]
    fn update_collection_persists_typed_credits_date_and_half_star_rating() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let created = library
            .create_collection(CreateCollection {
                name: "Astral Chain".into(),
                description: None,
                collection_type: CollectionType::Game,
            })
            .unwrap();

        let updated = library
            .update_collection(
                &created.id,
                UpdateCollection {
                    name: "Astral Chain".into(),
                    description: None,
                    collection_type: CollectionType::Game,
                    year: Some(2019),
                    original_title: None,
                    runtime_minutes: None,
                    author: None,
                    director: None,
                    developer: Some("  PlatinumGames  ".into()),
                    publisher: None,
                    platforms: None,
                    production_company: None,
                    release_date: Some("2019-08-30".into()),
                    external_score: Some(87),
                    my_score: Some(4.5),
                    personal_base: None,
                },
            )
            .unwrap();

        assert_eq!(updated.developer.as_deref(), Some("PlatinumGames"));
        assert_eq!(updated.production_company, None);
        assert_eq!(updated.release_date.as_deref(), Some("2019-08-30"));
        assert_eq!(updated.my_score, Some(4.5));
    }

    #[test]
    fn update_collection_rejects_invalid_date_and_personal_rating() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let created = create(&library, "Invalid metadata");
        let request = |release_date: Option<&str>, my_score: Option<f64>| UpdateCollection {
            name: "Invalid metadata".into(),
            description: None,
            collection_type: CollectionType::Manga,
            year: None,
            original_title: None,
            runtime_minutes: None,
            author: None,
            director: None,
            developer: None,
            publisher: None,
            platforms: None,
            production_company: None,
            release_date: release_date.map(str::to_owned),
            external_score: None,
            my_score,
            personal_base: None,
        };

        for date in ["2026-02-30", "2026-8-5", "+002026-01-01"] {
            assert!(matches!(
                library.update_collection(&created.id, request(Some(date), None)),
                Err(LibraryError::InvalidCollectionReleaseDate)
            ));
        }
        for score in [-0.5, 0.25, 5.5, f64::INFINITY] {
            assert!(matches!(
                library.update_collection(&created.id, request(None, Some(score))),
                Err(LibraryError::InvalidPersonalRating)
            ));
        }
    }

    #[test]
    fn showcase_membership_assigns_stable_order_per_type() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let first = create(&library, "First");
        let second = create(&library, "Second");

        assert_eq!(
            library
                .set_collection_showcase(&first.id, true)
                .unwrap()
                .showcase_order,
            Some(0)
        );
        assert_eq!(
            library
                .set_collection_showcase(&second.id, true)
                .unwrap()
                .showcase_order,
            Some(1)
        );
        assert_eq!(
            library
                .set_collection_showcase(&first.id, true)
                .unwrap()
                .showcase_order,
            Some(0)
        );
        let removed = library.set_collection_showcase(&first.id, false).unwrap();
        assert!(!removed.showcase);
        assert_eq!(removed.showcase_order, None);
    }

    #[test]
    fn showcase_order_ignores_hidden_gacha_rows() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let hidden = create(&library, "Hidden Gacha");
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE collections SET legacy_kind = 'gacha' WHERE id = ?1",
                [&hidden.id],
            )
            .unwrap();
        library.set_collection_showcase(&hidden.id, true).unwrap();

        let visible = create(&library, "Visible Game");
        let showcased = library.set_collection_showcase(&visible.id, true).unwrap();
        assert_eq!(showcased.showcase_order, Some(0));
    }

    #[test]
    fn reopening_preserves_manual_showcase_order_while_compacting_it() {
        let temp = tempfile::tempdir().unwrap();
        let first = {
            let library = Library::open(temp.path()).unwrap();
            let a = create(&library, "A");
            let b = create(&library, "B");
            library.set_collection_showcase(&a.id, true).unwrap();
            library.set_collection_showcase(&b.id, true).unwrap();
            library
                .connection()
                .unwrap()
                .execute(
                    "UPDATE collections
                     SET showcase_order = CASE id WHEN ?1 THEN 4 WHEN ?2 THEN 9 END
                     WHERE id IN (?1, ?2)",
                    rusqlite::params![b.id, a.id],
                )
                .unwrap();
            (a.id, b.id)
        };

        let library = Library::open(temp.path()).unwrap();
        let listed = library.list_collections().unwrap();
        let order = |id: &str| {
            listed
                .iter()
                .find(|item| item.id == id)
                .unwrap()
                .showcase_order
        };
        assert_eq!(order(&first.1), Some(0));
        assert_eq!(order(&first.0), Some(1));
    }

    #[test]
    fn ordinary_edit_preserves_imported_metadata_and_provider_identity() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let created = create(&library, "Imported Work");

        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE collections
                 SET year = 2024, author = 'Imported Author', genres = 'Fantasy',
                     overview = 'Imported overview'
                 WHERE id = ?1",
                [&created.id],
            )
            .unwrap();
        library
            .upsert_collection_external_binding(
                &created.id,
                ExternalBindingInput {
                    provider: "mangadex".into(),
                    external_id: "provider-42".into(),
                    provider_config_json: None,
                    provider_data_json: Some("{\"title\":\"Provider title\"}".into()),
                    last_synced_at: Some("2026-08-20T01:02:03Z".into()),
                },
            )
            .unwrap();
        let before = library
            .list_collection_external_bindings(&created.id)
            .unwrap();

        let updated = library
            .update_collection(
                &created.id,
                UpdateCollection {
                    name: "Renamed Work".into(),
                    description: None,
                    collection_type: CollectionType::Manga,
                    year: Some(2024),
                    original_title: None,
                    runtime_minutes: None,
                    author: Some("Imported Author".into()),
                    director: None,
                    developer: None,
                    publisher: None,
                    platforms: None,
                    production_company: None,
                    release_date: None,
                    external_score: None,
                    my_score: Some(4.5),
                    personal_base: None,
                },
            )
            .unwrap();

        assert_eq!(updated.name, "Renamed Work");
        assert_eq!(updated.my_score, Some(4.5));
        assert_eq!(updated.year, Some(2024));
        assert_eq!(updated.author.as_deref(), Some("Imported Author"));
        assert_eq!(updated.genres.as_deref(), Some("Fantasy"));
        assert_eq!(updated.overview.as_deref(), Some("Imported overview"));
        assert_eq!(
            library
                .list_collection_external_bindings(&created.id)
                .unwrap(),
            before
        );
    }

    #[test]
    fn summary_projects_selected_work_artwork() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collection = create(&library, "Dungeon Meshi");
        library
            .connection()
            .unwrap()
            .execute(
                "INSERT INTO collection_work_artworks (
                    id, collection_id, provider, provider_image_id, kind, relative_path,
                    mime_type, width, height, language, selected, created_at, updated_at
                 ) VALUES (
                    'art-1', ?1, 'mangadex', 'cover-1', 'cover',
                    'work-artwork/art-1.jpg', 'image/jpeg', 100, 150, 'ja', 0,
                    '2026-08-20T00:00:00Z', '2026-08-20T00:00:00Z'
                 )",
                [&collection.id],
            )
            .unwrap();

        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .selected_work_artwork_id,
            None
        );
        library
            .connection()
            .unwrap()
            .execute(
                "UPDATE collection_work_artworks SET selected = 1 WHERE id = 'art-1'",
                [],
            )
            .unwrap();
        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .selected_work_artwork_id
                .as_deref(),
            Some("art-1")
        );
    }

    #[test]
    fn summary_uses_first_volume_cover_when_no_selected_cover() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collection = create(&library, "Dungeon Meshi");
        let connection = library.connection().unwrap();
        for (id, provider_image_id) in [("volume-2-art", "volume-2"), ("volume-1-art", "volume-1")]
        {
            connection
                .execute(
                    "INSERT INTO collection_work_artworks (
                        id, collection_id, provider, provider_image_id, kind, relative_path,
                        mime_type, width, height, language, selected, created_at, updated_at
                     ) VALUES (?1, ?2, 'local', ?3, 'volume_cover', ?4,
                        'image/jpeg', 100, 150, NULL, 0,
                        '2026-08-20T00:00:00Z', '2026-08-20T00:00:00Z')",
                    rusqlite::params![
                        id,
                        collection.id,
                        provider_image_id,
                        format!("work-artwork/{id}.jpg")
                    ],
                )
                .unwrap();
        }
        for (id, volume_number, artwork_id) in [
            ("volume-2", 2, "volume-2-art"),
            ("volume-1", 1, "volume-1-art"),
        ] {
            connection
                .execute(
                    "INSERT INTO collection_volumes (
                        id, collection_id, volume_number, edition_index, sort_order,
                        cover_artwork_id, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, 0, ?3, ?4,
                        '2026-08-20T00:00:00Z', '2026-08-20T00:00:00Z')",
                    rusqlite::params![id, collection.id, volume_number, artwork_id],
                )
                .unwrap();
        }
        drop(connection);

        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .selected_work_artwork_id
                .as_deref(),
            Some("volume-1-art")
        );

        library
            .set_collection_volume_range(&collection.id, Some(2), None, false, false)
            .unwrap();
        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .selected_work_artwork_id
                .as_deref(),
            Some("volume-2-art")
        );

        library
            .connection()
            .unwrap()
            .execute(
                "INSERT INTO collection_work_artworks (
                    id, collection_id, provider, provider_image_id, kind, relative_path,
                    mime_type, width, height, language, selected, created_at, updated_at
                 ) VALUES (
                    'selected-cover-art', ?1, 'mangadex', 'selected-cover', 'cover',
                    'work-artwork/selected-cover.jpg', 'image/jpeg', 100, 150, NULL, 1,
                    '2026-08-20T00:00:00Z', '2026-08-20T00:00:00Z'
                 )",
                [&collection.id],
            )
            .unwrap();

        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .selected_work_artwork_id
                .as_deref(),
            Some("selected-cover-art")
        );
    }

    #[test]
    fn projects_selected_cover_and_hero_independently() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collection = create(&library, "Sega Game");
        let connection = library.connection().unwrap();
        connection
            .execute(
                "UPDATE collections
                 SET publisher = 'Sega', platforms = 'Dreamcast · Windows'
                 WHERE id = ?1",
                [&collection.id],
            )
            .unwrap();
        for (id, kind) in [("cover-art", "cover"), ("hero-art", "hero")] {
            connection
                .execute(
                    "INSERT INTO collection_work_artworks (
                        id, collection_id, provider, provider_image_id, kind, relative_path,
                        mime_type, width, height, language, selected, created_at, updated_at
                     ) VALUES (?1, ?2, 'igdb', ?3, ?4,
                        ?5, 'image/jpeg', 100, 150, NULL, 1,
                        '2026-08-20T00:00:00Z', '2026-08-20T00:00:00Z')",
                    rusqlite::params![
                        id,
                        collection.id,
                        id,
                        kind,
                        format!("work-artwork/{id}.jpg")
                    ],
                )
                .unwrap();
        }
        drop(connection);

        let game = library.get_collection(&collection.id).unwrap();
        assert_eq!(game.selected_work_artwork_id.as_deref(), Some("cover-art"));
        assert_eq!(game.selected_hero_artwork_id.as_deref(), Some("hero-art"));
        assert_eq!(game.publisher.as_deref(), Some("Sega"));
        assert_eq!(game.platforms.as_deref(), Some("Dreamcast · Windows"));
    }

    #[test]
    fn collection_summary_counts_only_unread_release_events() {
        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collection = create(&library, "Dungeon Meshi");
        let connection = library.connection().unwrap();
        for (id, read_at) in [
            ("event-1", None),
            ("event-2", None),
            ("event-3", Some("2026-08-22T01:00:00Z")),
        ] {
            connection
                .execute(
                    "INSERT INTO release_watch_events (
                        id, collection_id, event_kind, volume_number,
                        previous_value, current_value, detected_at, read_at
                     ) VALUES (?1, ?2, 'new_volume', 1, NULL, '2026-09-01',
                        '2026-08-22T00:00:00Z', ?3)",
                    rusqlite::params![id, collection.id, read_at],
                )
                .unwrap();
        }
        drop(connection);

        assert_eq!(
            library
                .get_collection(&collection.id)
                .unwrap()
                .unread_release_count,
            2
        );
    }

    /// PERF-ALL-001 tighten-only gate. The collection list must cost VM steps in proportion to
    /// memberships, not collections x assets. The planner-chosen plain-`JOIN` form (the query
    /// before the fix) runs on the same fixture to prove identical rows and that the threshold
    /// catches the regression. Lower `MAX_VM_STEPS` after a verified improvement; raise it only
    /// with a justified, measured reason.
    #[test]
    fn list_collections_vm_steps_stay_proportional_to_memberships() {
        const ASSETS: usize = 2_000;
        const COLLECTIONS: usize = 60;
        const LINKS_PER_COLLECTION: usize = 25;
        // Measured on this fixture (bundled SQLite of rusqlite 0.40): fixed query 35,361,
        // plain-`JOIN` plan 1,002,596.
        const MAX_VM_STEPS: i32 = 40_000;

        let temp = tempfile::tempdir().unwrap();
        let library = Library::open(temp.path()).unwrap();
        let collections = (0..COLLECTIONS)
            .map(|index| create(&library, &format!("Collection {index:02}")))
            .collect::<Vec<_>>();
        {
            let mut connection = library.connection().unwrap();
            let transaction = connection.transaction().unwrap();
            {
                let mut asset = transaction
                    .prepare(
                        "INSERT INTO assets (
                            id, content_hash, media_kind, original_name, relative_path,
                            thumbnail_relative_path, byte_size, width, height, collected_at,
                            status
                         ) VALUES (?1, 'hash-' || ?1, 'image', ?1 || '.png',
                            'assets/' || ?1 || '.png', 'thumbnails/' || ?1 || '.webp',
                            1, 1, 1, '2026-08-16T00:00:00Z', ?2)",
                    )
                    .unwrap();
                for index in 0..ASSETS {
                    let status = if index % 7 == 3 { "trash" } else { "normal" };
                    asset
                        .execute(rusqlite::params![format!("asset-{index:05}"), status])
                        .unwrap();
                }
                let mut link = transaction
                    .prepare(
                        "INSERT INTO collection_assets (collection_id, asset_id, added_at)
                         VALUES (?1, ?2, ?3)",
                    )
                    .unwrap();
                for (position, collection) in collections.iter().enumerate() {
                    // Every tenth collection stays empty; the others share some assets and
                    // tie on added_at so the fallback cover's asset_id tiebreak is exercised.
                    if position % 10 == 0 {
                        continue;
                    }
                    for slot in 0..LINKS_PER_COLLECTION {
                        let asset = (position * 31 + slot * 53) % ASSETS;
                        link.execute(rusqlite::params![
                            collection.id,
                            format!("asset-{asset:05}"),
                            format!("2026-08-{:02}T00:00:00Z", 1 + slot % 5),
                        ])
                        .unwrap();
                    }
                }
            }
            // Explicit covers: a normal member, a trashed member or a normal non-member.
            for (position, collection) in collections.iter().enumerate().skip(1).step_by(4) {
                let pick = match (position / 4) % 3 {
                    0 => {
                        "SELECT link.asset_id FROM collection_assets AS link
                         JOIN assets AS asset ON asset.id = link.asset_id
                         WHERE link.collection_id = ?1 AND asset.status = 'normal'
                         ORDER BY link.asset_id DESC LIMIT 1"
                    }
                    1 => {
                        "SELECT link.asset_id FROM collection_assets AS link
                         JOIN assets AS asset ON asset.id = link.asset_id
                         WHERE link.collection_id = ?1 AND asset.status = 'trash'
                         ORDER BY link.asset_id LIMIT 1"
                    }
                    _ => {
                        "SELECT id FROM assets
                         WHERE status = 'normal' AND id NOT IN (
                             SELECT asset_id FROM collection_assets WHERE collection_id = ?1
                         )
                         ORDER BY id LIMIT 1"
                    }
                };
                let cover: String = transaction
                    .query_row(pick, [&collection.id], |row| row.get(0))
                    .unwrap();
                transaction
                    .execute(
                        "UPDATE collections SET cover_asset_id = ?2, updated_at = ?3
                         WHERE id = ?1",
                        rusqlite::params![collection.id, cover, "2026-09-01T00:00:00Z"],
                    )
                    .unwrap();
            }
            transaction.commit().unwrap();
        }

        let connection = library.connection().unwrap();
        let (fixed_rows, fixed_steps, planner_rows, planner_steps) =
            list_collections_fixed_and_plain_join(&connection);
        eprintln!("list_collections VM steps: fixed {fixed_steps}, plain JOIN {planner_steps}");

        assert_eq!(fixed_rows.len(), COLLECTIONS);
        assert_eq!(fixed_rows, planner_rows);
        let counted = fixed_rows
            .iter()
            .filter(|row| row[8] != rusqlite::types::Value::Integer(0))
            .count();
        assert_eq!(counted, COLLECTIONS - COLLECTIONS / 10);
        assert!(
            fixed_steps <= MAX_VM_STEPS,
            "list_collections VM steps {fixed_steps} exceed the gate {MAX_VM_STEPS}"
        );
        assert!(
            planner_steps > MAX_VM_STEPS,
            "the pre-fix plan ({planner_steps} VM steps) no longer exceeds the gate"
        );
    }

    /// Real-data equality check for the list query rewrite. Point
    /// `LAKOMICS_COLLECTIONS_SNAPSHOT_DB` at the `library.sqlite` of a snapshot copy (for
    /// example one kept by `perf_probe --keep-snapshot`), never at the live library; it is
    /// opened read-only.
    #[test]
    #[ignore = "needs LAKOMICS_COLLECTIONS_SNAPSHOT_DB"]
    fn list_collections_matches_plain_join_plan_on_snapshot() {
        let path = std::env::var_os("LAKOMICS_COLLECTIONS_SNAPSHOT_DB")
            .expect("LAKOMICS_COLLECTIONS_SNAPSHOT_DB");
        let connection =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let (fixed_rows, fixed_steps, planner_rows, planner_steps) =
            list_collections_fixed_and_plain_join(&connection);
        eprintln!(
            "rows {}; VM steps: fixed {fixed_steps}, plain JOIN {planner_steps}",
            fixed_rows.len()
        );
        assert_eq!(fixed_rows, planner_rows);
    }

    type Rows = Vec<Vec<rusqlite::types::Value>>;

    /// Runs the product list query and its plain-`JOIN` form (the query before the fix) and
    /// returns every column of every row with each statement's VM steps.
    fn list_collections_fixed_and_plain_join(
        connection: &rusqlite::Connection,
    ) -> (Rows, i32, Rows, i32) {
        let fixed_sql = super::list_collections_sql();
        assert_eq!(fixed_sql.matches("CROSS JOIN").count(), 2);
        let run = |sql: &str| {
            let mut statement = connection.prepare(sql).unwrap();
            let columns = statement.column_count();
            let rows = statement
                .query_map([], |row| {
                    (0..columns)
                        .map(|index| row.get::<_, rusqlite::types::Value>(index))
                        .collect::<rusqlite::Result<Vec<_>>>()
                })
                .unwrap()
                .collect::<rusqlite::Result<Vec<_>>>()
                .unwrap();
            let steps = statement.get_status(rusqlite::StatementStatus::VmStep);
            (rows, steps)
        };
        let (fixed_rows, fixed_steps) = run(&fixed_sql);
        let (planner_rows, planner_steps) = run(&fixed_sql.replace("CROSS JOIN", "JOIN"));
        (fixed_rows, fixed_steps, planner_rows, planner_steps)
    }

    fn create(library: &Library, name: &str) -> CollectionSummary {
        library
            .create_collection(CreateCollection {
                name: name.into(),
                description: None,
                collection_type: CollectionType::Manga,
            })
            .unwrap()
    }

    fn insert_asset(library: &Library, id: &str, status: &str) {
        library
            .connection()
            .unwrap()
            .execute(
                "INSERT INTO assets (
                    id, content_hash, media_kind, original_name, relative_path,
                    thumbnail_relative_path, byte_size, width, height, collected_at, status
                 ) VALUES (?1, ?2, 'image', ?3, ?4, ?5, 1, 1, 1,
                    '2026-08-16T00:00:00Z', ?6)",
                rusqlite::params![
                    id,
                    format!("hash-{id}"),
                    format!("{id}.png"),
                    format!("assets/{id}.png"),
                    format!("thumbnails/{id}.webp"),
                    status,
                ],
            )
            .unwrap();
    }
}
