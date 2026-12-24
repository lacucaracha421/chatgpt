use rusqlite::{params, Connection, OptionalExtension};

use super::LibraryError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct CharacterScope {
    pub series_classification_ids: Vec<String>,
}

/// The broad-folder rule (2026-09-12): an image filed directly in a folder without a
/// registered series ancestor is compared with every registered series below that folder.
/// A library setting, off by default since 2026-09-27.
pub(super) fn broad_folder_scope_enabled(
    connection: &Connection,
) -> std::result::Result<bool, LibraryError> {
    Ok(connection
        .query_row(
            "SELECT broad_folder_scope FROM character_autotag_control WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

/// SQL condition on a `character_autotag_jobs` row aliased `j`: the job may run now, because
/// the broad-folder rule is on or its folder has a registered series ancestor (or is one).
/// Broad-folder jobs kept while the rule is off wait, unclaimed, until it is turned back on.
pub(super) const JOB_SCOPE_ALLOWED_SQL: &str = "(EXISTS(SELECT 1 FROM character_autotag_control WHERE singleton=1 AND broad_folder_scope=1)
    OR EXISTS(SELECT 1 FROM json_each(j.classification_ids) k WHERE k.value IN (
        WITH RECURSIVE covered(id) AS (
            SELECT classification_id FROM character_series
            UNION SELECT c.id FROM classification_entries c JOIN covered p ON c.parent_id=p.id
        ) SELECT id FROM covered)))";

/// Registered-series folders and everything below them. An image whose folder is outside
/// this set is a broad-folder image.
pub(super) fn series_covered_folders(
    connection: &Connection,
) -> std::result::Result<std::collections::HashSet<String>, LibraryError> {
    Ok(connection
        .prepare(
            "WITH RECURSIVE covered(id) AS (
                SELECT classification_id FROM character_series
                UNION SELECT c.id FROM classification_entries c JOIN covered p ON c.parent_id=p.id
             ) SELECT id FROM covered",
        )?
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<_, _>>()?)
}

pub(super) fn resolve_character_scope(
    connection: &Connection,
    asset_id: &str,
) -> std::result::Result<Option<CharacterScope>, LibraryError> {
    let broad = broad_folder_scope_enabled(connection)?;
    resolve_character_scope_with(connection, asset_id, broad)
}

/// True when only the switched-off broad-folder rule keeps the image out of scope.
pub(super) fn broad_scope_switched_off(
    connection: &Connection,
    asset_id: &str,
) -> std::result::Result<bool, LibraryError> {
    Ok(!broad_folder_scope_enabled(connection)?
        && resolve_character_scope_with(connection, asset_id, true)?.is_some())
}

fn resolve_character_scope_with(
    connection: &Connection,
    asset_id: &str,
    broad: bool,
) -> std::result::Result<Option<CharacterScope>, LibraryError> {
    let classification_ids = connection
        .prepare(
            "SELECT classification_id FROM asset_classifications
             WHERE asset_id=?1 ORDER BY classification_id",
        )?
        .query_map([asset_id], |row| row.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let [classification_id] = classification_ids.as_slice() else {
        return Ok(None);
    };
    resolve_from_folder(connection, asset_id, classification_id, broad)
}

pub(super) fn resolve_from_folder(
    connection: &Connection,
    asset_id: &str,
    classification_id: &str,
    broad: bool,
) -> std::result::Result<Option<CharacterScope>, LibraryError> {
    let folder_excluded: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_excluded_folders WHERE id=?1)",
        [classification_id],
        |row| row.get(0),
    )?;
    if folder_excluded {
        return Ok(None);
    }

    let in_originals: bool = connection.query_row(
        "WITH RECURSIVE lineage(id,parent_id) AS (
            SELECT id,parent_id FROM classification_entries WHERE id=?1
            UNION ALL
            SELECT c.id,c.parent_id FROM classification_entries c JOIN lineage p ON c.id=p.parent_id
         )
         SELECT EXISTS(
            SELECT 1 FROM lineage l JOIN classification_roles r ON r.classification_id=l.id
            WHERE r.role='originals'
         )",
        [classification_id],
        |row| row.get(0),
    )?;
    if in_originals {
        return Ok(None);
    }

    let series: Option<(String, bool)> = connection
        .query_row(
            "WITH RECURSIVE lineage(id,parent_id,depth) AS (
                SELECT id,parent_id,0 FROM classification_entries WHERE id=?1
                UNION ALL
                SELECT c.id,c.parent_id,p.depth+1
                FROM classification_entries c JOIN lineage p ON c.id=p.parent_id
             )
             SELECT l.id,s.auto_classify FROM lineage l
             JOIN character_series s ON s.classification_id=l.id
             ORDER BY l.depth,l.id LIMIT 1",
            [classification_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    // An explicit series remains authoritative, including its opt-out. Only a
    // source without a registered ancestor may infer among descendant series.
    let candidates = match series {
        Some((id, true)) => vec![id],
        Some((_, false)) => return Ok(None),
        None if !broad => return Ok(None),
        None => connection
            .prepare(
                "WITH RECURSIVE descendants(id) AS (
                SELECT id FROM classification_entries WHERE id=?1
                UNION SELECT c.id FROM classification_entries c JOIN descendants d ON c.parent_id=d.id
             )
             SELECT s.classification_id FROM character_series s
             JOIN descendants d ON d.id=s.classification_id
             WHERE s.auto_classify=1 AND s.classification_id NOT IN (SELECT id FROM character_excluded_folders) ORDER BY s.classification_id",
            )?
            .query_map([classification_id], |row| row.get::<_, String>(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?,
    };
    let mut series_classification_ids = Vec::new();
    for id in candidates {
        let excluded: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE series_id=?1 AND asset_id=?2)",
            params![id, asset_id], |row| row.get(0),
        )?;
        if !excluded
            && !super::classification::classification_in_role_scope(connection, &id, "originals")?
        {
            series_classification_ids.push(id);
        }
    }
    Ok((!series_classification_ids.is_empty()).then_some(CharacterScope {
        series_classification_ids,
    }))
}

pub(crate) const ASSIGNMENT_MANUAL: &str = "manual";
pub(crate) const ASSIGNMENT_USER_CORRECTED: &str = "user_corrected";
pub(crate) const ASSIGNMENT_AUTO_UNMATCHED: &str = "auto_unmatched";
pub(crate) const ASSIGNMENT_AUTO_WORK_TAG: &str = "auto_work_tag";

pub(super) fn mark_user_corrected(
    connection: &Connection,
    asset_id: &str,
) -> std::result::Result<(), LibraryError> {
    set_assignment_source(connection, asset_id, ASSIGNMENT_USER_CORRECTED)
}

pub(super) fn set_assignment_source(
    connection: &Connection,
    asset_id: &str,
    source: &str,
) -> std::result::Result<(), LibraryError> {
    connection.execute(
        "INSERT INTO asset_routing_state(asset_id, assignment_source, updated_at)
         VALUES(?1, ?2, ?3)
         ON CONFLICT(asset_id) DO UPDATE SET
             assignment_source = excluded.assignment_source,
             updated_at = excluded.updated_at",
        params![asset_id, source, chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

pub(super) fn record_auto_move(
    connection: &Connection,
    asset_id: &str,
    from_classification_id: &str,
    source: &str,
) -> std::result::Result<(), LibraryError> {
    connection.execute(
        "INSERT INTO asset_routing_state(asset_id, initial_classification_id, assignment_source, updated_at)
         VALUES(?1, ?2, ?3, ?4)
         ON CONFLICT(asset_id) DO UPDATE SET
             initial_classification_id = COALESCE(asset_routing_state.initial_classification_id, excluded.initial_classification_id),
             assignment_source = excluded.assignment_source,
             updated_at = excluded.updated_at",
        params![
            asset_id,
            from_classification_id,
            source,
            chrono::Utc::now().to_rfc3339()
        ],
    )?;
    Ok(())
}

/// True when the user has explicitly corrected this asset's folder or character assignment.
pub(super) fn is_user_corrected(
    connection: &Connection,
    asset_id: &str,
) -> std::result::Result<bool, LibraryError> {
    Ok(connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM asset_routing_state
            WHERE asset_id=?1 AND assignment_source='user_corrected'
         ) OR EXISTS(
            SELECT 1 FROM character_decisions
            WHERE source_asset_id=?1 AND origin='manual'
         )",
        [asset_id],
        |row| row.get(0),
    )?)
}

/// Whether a person's choice fixes where this image is filed. In a broad folder, saying only
/// "not this character" does not: the image still needs a work folder.
pub(super) fn placement_protected(
    connection: &Connection,
    asset_id: &str,
    folder_id: &str,
) -> std::result::Result<bool, LibraryError> {
    if !is_user_corrected(connection, asset_id)? {
        return Ok(false);
    }
    if nearest_registered_series(connection, folder_id)?.is_some() {
        return Ok(true);
    }
    Ok(connection.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM asset_routing_state
            WHERE asset_id=?1 AND assignment_source='user_corrected'
         ) OR EXISTS(
            SELECT 1 FROM character_decisions
            WHERE source_asset_id=?1 AND origin='manual' AND decision<>'rejected'
         )",
        [asset_id],
        |row| row.get(0),
    )?)
}

/// The user already declined moving this image to that series.
pub(super) fn series_dismissed(
    connection: &Connection,
    asset_id: &str,
    series_id: &str,
) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_series_suggestion_dismissals
         WHERE asset_id=?1 AND series_classification_id=?2)",
        [asset_id, series_id],
        |row| row.get(0),
    )
}

/// A cleared manual placement must not keep unrelated future matches blocked.
pub(super) fn has_manual_membership(
    connection: &Connection,
    asset_id: &str,
    include_extras: bool,
) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_decisions d
         JOIN character_targets t ON t.id=d.target_id
         WHERE d.source_asset_id=?1 AND d.origin='manual' AND d.decision='accepted'
           AND (?2 OR t.role='character')
           AND d.sequence=(SELECT MAX(x.sequence) FROM character_decisions x
              WHERE x.target_id=d.target_id AND x.source_asset_id=d.source_asset_id))",
        params![asset_id, include_extras],
        |r| r.get(0),
    )
}

/// Nearest registered character series covering `classification_id` (itself or an ancestor).
pub(super) fn nearest_registered_series(
    connection: &Connection,
    classification_id: &str,
) -> std::result::Result<Option<String>, LibraryError> {
    Ok(connection
        .query_row(
            "WITH RECURSIVE lineage(id, parent_id, depth) AS (
                SELECT id, parent_id, 0 FROM classification_entries WHERE id=?1
                UNION ALL
                SELECT c.id, c.parent_id, p.depth + 1
                FROM classification_entries c JOIN lineage p ON c.id = p.parent_id
             )
             SELECT l.id FROM lineage l
             JOIN character_series s ON s.classification_id = l.id
             ORDER BY l.depth, l.id LIMIT 1",
            [classification_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Configured unmatched fallback series for a broad folder (e.g. 게임 -> 게임 모음).
pub(super) fn broad_folder_fallback_in(
    connection: &Connection,
    folder_id: &str,
) -> std::result::Result<Option<String>, LibraryError> {
    Ok(connection
        .query_row(
            "SELECT fallback_series_id FROM character_broad_folder_fallbacks WHERE folder_id=?1",
            [folder_id],
            |row| row.get(0),
        )
        .optional()?)
}

/// Only broad ancestors of eligible series are valid destinations in Settings.
pub(super) fn fallback_choices(
    connection: &Connection,
) -> rusqlite::Result<Vec<(String, String, String, String)>> {
    let mut stmt = connection.prepare(
        "WITH RECURSIVE ancestors(folder, series) AS (
            SELECT c.parent_id, c.id FROM character_series s
            JOIN classification_entries c ON c.id=s.classification_id
            WHERE s.auto_classify=1 AND c.parent_id IS NOT NULL
              AND c.id NOT IN (SELECT id FROM character_excluded_folders)
            UNION
            SELECT c.parent_id, a.series FROM ancestors a
            JOIN classification_entries c ON c.id=a.folder WHERE c.parent_id IS NOT NULL
         ), covered(id) AS (
            SELECT classification_id FROM character_series
            UNION SELECT classification_id FROM classification_roles WHERE role='originals'
            UNION SELECT c.id FROM classification_entries c JOIN covered p ON p.id=c.parent_id
         ), originals(id) AS (
            SELECT classification_id FROM classification_roles WHERE role='originals'
            UNION SELECT c.id FROM classification_entries c JOIN originals p ON p.id=c.parent_id
         )
         SELECT f.id, f.name, s.id, s.name FROM ancestors a
         JOIN classification_entries f ON f.id=a.folder
         JOIN classification_entries s ON s.id=a.series
         WHERE f.id NOT IN covered AND s.id NOT IN originals
         ORDER BY f.name COLLATE NOCASE,f.id,s.name COLLATE NOCASE,s.id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    rows.collect()
}

impl super::Library {
    pub fn set_character_broad_folder_fallback(
        &self,
        folder_id: &str,
        fallback_series_id: Option<&str>,
    ) -> std::result::Result<(), LibraryError> {
        let mut db = self.connection()?;
        let connection = db.transaction()?;
        match fallback_series_id {
            Some(series_id) => {
                if !fallback_choices(&connection)?.iter().any(|(folder, _, series, _)|
                    folder == folder_id && series == series_id)
                {
                    return Err(LibraryError::InvalidAssetSelection);
                }
                connection.execute(
                    "INSERT INTO character_broad_folder_fallbacks(folder_id, fallback_series_id, updated_at)
                     VALUES(?1, ?2, ?3)
                     ON CONFLICT(folder_id) DO UPDATE SET
                         fallback_series_id = excluded.fallback_series_id,
                         updated_at = excluded.updated_at",
                    params![folder_id, series_id, chrono::Utc::now().to_rfc3339()],
                )?;
            }
            None => {
                connection.execute(
                    "DELETE FROM character_broad_folder_fallbacks WHERE folder_id=?1",
                    [folder_id],
                )?;
            }
        }
        connection.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub fn character_broad_folder_fallback(
        &self,
        folder_id: &str,
    ) -> std::result::Result<Option<String>, LibraryError> {
        let connection = self.connection()?;
        broad_folder_fallback_in(&connection, folder_id)
    }

    #[cfg(test)]
    pub fn asset_routing_state(
        &self,
        asset_id: &str,
    ) -> std::result::Result<Option<(Option<String>, String)>, LibraryError> {
        let connection = self.connection()?;
        Ok(connection
            .query_row(
                "SELECT initial_classification_id, assignment_source
                 FROM asset_routing_state WHERE asset_id=?1",
                [asset_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }
}
