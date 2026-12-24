#[cfg(test)]
use rusqlite::params;

#[cfg(test)]
use crate::library::models::{AssetQuery, AssetSort};
#[cfg(test)]
use crate::library::error::LibraryError;
#[cfg(test)]
use crate::library::{validated_asset_ids, Library};

#[cfg(test)]
impl Library {
    pub fn set_asset_favorite(&self, asset_id: &str, favorite: bool) -> Result<(), LibraryError> {
        self.set_assets_favorite(&[asset_id.to_owned()], favorite)
    }

    pub fn set_assets_favorite(
        &self,
        asset_ids: &[String],
        favorite: bool,
    ) -> Result<(), LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let asset_ids = validated_asset_ids(&transaction, asset_ids)?;
        for asset_id in asset_ids {
            let changed = transaction.execute(
                "UPDATE assets SET favorite = ?2 WHERE id = ?1 AND status = 'normal'",
                params![asset_id, favorite],
            )?;
            if changed == 0 {
                return Err(LibraryError::AssetNotFound);
            }
        }
        transaction.commit()?;
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn legacy_favorite_flag_does_not_fill_album_hearts() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    insert_asset(&library, "asset-a", "hash-a", "2026-07-30T00:00:00Z");
    insert_asset(&library, "asset-b", "hash-b", "2026-07-31T00:00:00Z");

    library.set_asset_favorite("asset-a", true).unwrap();
    let page = library
        .list_assets(query(AssetSort::Newest, true, 20))
        .unwrap();

    assert!(page.items.is_empty());
    assert!(!library.get_asset("asset-a").unwrap().favorite);
    assert_eq!(legacy_favorite_ids(&library), ["asset-a"]);

    library.set_asset_favorite("asset-a", false).unwrap();
    assert!(library
        .list_assets(query(AssetSort::Newest, true, 20))
        .unwrap()
        .items
        .is_empty());
}

#[cfg(test)]
#[test]
fn setting_a_missing_asset_favorite_returns_asset_not_found() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();

    let error = library.set_asset_favorite("missing", true).unwrap_err();

    assert!(matches!(error, LibraryError::AssetNotFound));
}

#[cfg(test)]
#[test]
fn batch_favorite_update_is_atomic() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    insert_asset(&library, "asset-a", "hash-a", "2026-07-30T00:00:00Z");
    insert_asset(&library, "asset-b", "hash-b", "2026-07-31T00:00:00Z");

    library
        .set_assets_favorite(&["asset-a".into(), "asset-b".into()], true)
        .unwrap();
    assert_eq!(
        legacy_favorite_ids(&library),
        ["asset-b", "asset-a"]
    );

    let error = library
        .set_assets_favorite(&["asset-a".into(), "missing".into()], false)
        .unwrap_err();
    assert!(matches!(error, LibraryError::AssetNotFound));
    assert_eq!(
        legacy_favorite_ids(&library),
        ["asset-b", "asset-a"]
    );
}

#[cfg(test)]
fn query(sort: AssetSort, favorite_only: bool, limit: u32) -> AssetQuery {
    AssetQuery {
        classification_id: None,
        album_id: None,
        collection_id: None,
        direct_only: false,
        favorite_only,
        unclassified_only: false,
        sort,
        random_pivot: None,
        after: None,
        limit,
        ..Default::default()
    }
}

#[cfg(test)]
fn legacy_favorite_ids(library: &Library) -> Vec<String> {
    let connection = library.connection().unwrap();
    let mut query = connection.prepare("SELECT id FROM assets WHERE favorite=1 ORDER BY collected_at DESC,id DESC").unwrap();
    query.query_map([], |row| row.get(0)).unwrap().collect::<Result<Vec<_>, _>>().unwrap()
}

#[cfg(test)]
fn insert_asset(library: &Library, id: &str, content_hash: &str, collected_at: &str) {
    library
        .connection()
        .unwrap()
        .execute(
            "INSERT INTO assets (
                id, content_hash, media_kind, original_name, relative_path,
                thumbnail_relative_path, byte_size, width, height, collected_at
             ) VALUES (?1, ?2, 'image', ?3, ?4, ?5, 1, 400, 200, ?6)",
            params![
                id,
                content_hash,
                format!("{id}.png"),
                format!("assets/{id}.png"),
                format!("thumbnails/{id}.webp"),
                collected_at,
            ],
        )
        .unwrap();
}
