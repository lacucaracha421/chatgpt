use super::{error::LibraryError, Library};
use rusqlite::Connection;
#[cfg(test)]
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticCount {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityStatistic {
    pub id: String,
    pub label: String,
    pub count: i64,
    pub last_opened_at: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyStatistic {
    pub local_date: String,
    pub asset_opens: i64,
    pub collection_opens: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStatistics {
    pub assets: i64,
    pub collections: i64,
    pub favorites: i64,
    pub unclassified: i64,
    pub original_recorded_bytes: i64,
    pub media_kinds: Vec<StatisticCount>,
    pub collected_months: Vec<StatisticCount>,
    pub creators: Vec<StatisticCount>,
    pub classifications: Vec<StatisticCount>,
    pub collection_and_daily_started_at: String,
    pub most_opened_assets: Vec<ActivityStatistic>,
    pub most_opened_collections: Vec<ActivityStatistic>,
    pub long_unseen_assets: Vec<ActivityStatistic>,
    pub daily: Vec<DailyStatistic>,
}

fn counts(connection: &Connection, sql: &str) -> Result<Vec<StatisticCount>, LibraryError> {
    Ok(connection
        .prepare(sql)?
        .query_map([], |row| {
            Ok(StatisticCount {
                label: row.get(0)?,
                count: row.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}
fn activity(connection: &Connection, sql: &str) -> Result<Vec<ActivityStatistic>, LibraryError> {
    Ok(connection
        .prepare(sql)?
        .query_map([], |row| {
            Ok(ActivityStatistic {
                id: row.get(0)?,
                label: row.get(1)?,
                count: row.get(2)?,
                last_opened_at: row.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

fn inventory(connection: &Connection) -> Result<LibraryStatistics, LibraryError> {
    let (assets, favorites, original_recorded_bytes) = connection.query_row(
        "SELECT COUNT(*), COALESCE(SUM(favorite),0), COALESCE(SUM(byte_size),0) FROM assets WHERE status='normal' AND import_source IS NOT 'favorite_cover'", [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    Ok(LibraryStatistics {
        assets, favorites, original_recorded_bytes,
        collections: connection.query_row("SELECT COUNT(*) FROM collections", [], |row| row.get(0))?,
        unclassified: connection.query_row("SELECT COUNT(*) FROM assets a WHERE status='normal' AND import_source IS NOT 'favorite_cover' AND NOT EXISTS (SELECT 1 FROM asset_classifications c WHERE c.asset_id=a.id)", [], |row| row.get(0))?,
        media_kinds: counts(connection, "SELECT media_kind, COUNT(*) FROM assets WHERE status='normal' AND import_source IS NOT 'favorite_cover' GROUP BY media_kind ORDER BY COUNT(*) DESC, media_kind")?,
        collected_months: counts(connection, "SELECT strftime('%Y-%m', collected_at, 'localtime') AS month, COUNT(*) FROM assets WHERE status='normal' AND import_source IS NOT 'favorite_cover' AND month IS NOT NULL GROUP BY month ORDER BY month DESC LIMIT 24")?,
        // Top artists resolve through the artist hub: merged keys count together and a
        // user-defined name wins over the source name.
        creators: counts(connection, "SELECT COALESCE(MAX(artist.display_name), NULLIF(MAX(asset.creator_name),''), NULLIF(MAX(asset.creator_handle),''), MAX(asset.creator_url), MAX(assignment.source_handle)), COUNT(*) FROM assets AS asset JOIN asset_artist_scope AS scope ON scope.asset_id = asset.id LEFT JOIN artists AS artist ON scope.scope_ref LIKE 'artist:%' AND artist.id = substr(scope.scope_ref, 8) LEFT JOIN asset_artist_assignments AS assignment ON assignment.asset_id = asset.id WHERE asset.status='normal' AND asset.import_source IS NOT 'favorite_cover' AND scope.scope_ref NOT LIKE 'unknown:%' AND scope.scope_ref <> '' GROUP BY scope.scope_ref ORDER BY COUNT(*) DESC, 1 LIMIT 10")?,
        classifications: counts(connection, "SELECT c.name, COUNT(*) FROM asset_classifications l JOIN classification_entries c ON c.id=l.classification_id JOIN assets a ON a.id=l.asset_id WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' GROUP BY c.id ORDER BY COUNT(*) DESC, c.name, c.id LIMIT 10")?,
        collection_and_daily_started_at: connection.query_row("SELECT started_at FROM activity_telemetry WHERE singleton=1", [], |row| row.get(0))?,
        most_opened_assets: activity(connection, "SELECT a.id, COALESCE(NULLIF(a.title,''), a.original_name), h.open_count, h.last_opened_at FROM asset_activity h JOIN assets a ON a.id=h.asset_id WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND h.open_count>0 AND h.last_opened_at IS NOT NULL ORDER BY h.open_count DESC, h.last_opened_at DESC, a.id LIMIT 10")?,
        most_opened_collections: activity(connection, "SELECT c.id, c.name, h.open_count, h.last_opened_at FROM collection_activity h JOIN collections c ON c.id=h.collection_id ORDER BY h.open_count DESC, h.last_opened_at DESC, c.id LIMIT 10")?,
        long_unseen_assets: activity(connection, "SELECT a.id, COALESCE(NULLIF(a.title,''), a.original_name), h.open_count, h.last_opened_at FROM asset_activity h JOIN assets a ON a.id=h.asset_id WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover' AND h.open_count>0 AND julianday(h.last_opened_at) < julianday('now', '-30 days') ORDER BY julianday(h.last_opened_at), a.id LIMIT 10")?,
        daily: connection.prepare("SELECT local_date, SUM(CASE WHEN entity_kind='asset' THEN open_count ELSE 0 END), SUM(CASE WHEN entity_kind='collection' THEN open_count ELSE 0 END) FROM activity_daily WHERE local_date >= date('now','localtime','-29 days') GROUP BY local_date ORDER BY local_date DESC LIMIT 30")?
            .query_map([], |row| Ok(DailyStatistic { local_date: row.get(0)?, asset_opens: row.get(1)?, collection_opens: row.get(2)? }))?.collect::<Result<_, _>>()?,
    })
}

impl Library {
    pub fn get_library_statistics(&self) -> Result<LibraryStatistics, LibraryError> {
        inventory(&*self.connection()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Library) {
        let directory = tempfile::tempdir().unwrap();
        let library = Library::open(directory.path()).unwrap();
        (directory, library)
    }
    fn asset(connection: &Connection, id: &str, status: &str) {
        connection.execute("INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at,status,favorite,creator_name,creator_handle)
            VALUES (?1,?1,'image',?1,?1,?1||'.webp',12,1,1,'2026-01-15T12:00:00Z',?2,1,'Creator','creator')", params![id,status]).unwrap();
    }

    #[test]
    fn inventory_uses_normal_assets_direct_classifications_and_actual_opens() {
        let (_directory, library) = fixture();
        {
            let guard = library.connection().unwrap();
            let connection: &Connection = &guard;
            asset(connection, "a", "normal");
            asset(connection, "b", "normal");
            asset(connection, "trash", "trash");
            connection.execute("INSERT INTO classification_entries(id,kind,name,parent_id,created_at) VALUES ('root','root','Parent',NULL,'2026-01-01')", []).unwrap();
            connection.execute("INSERT INTO classification_entries(id,kind,name,parent_id,created_at) VALUES ('child','tag','Child','root','2026-01-01')", []).unwrap();
            connection
                .execute("INSERT INTO asset_classifications VALUES ('a','child')", [])
                .unwrap();
            super::super::revisit::record_asset_opened(connection, "a", "2020-01-01T00:00:00Z")
                .unwrap();
            super::super::revisit::record_assets_exposed(
                connection,
                &["b".into()],
                "2026-01-01T00:00:00Z",
            )
            .unwrap();
            let stats = inventory(connection).unwrap();
            assert_eq!(
                (
                    stats.assets,
                    stats.favorites,
                    stats.original_recorded_bytes,
                    stats.unclassified
                ),
                (2, 2, 24, 1)
            );
            assert_eq!(
                (
                    stats.classifications[0].label.as_str(),
                    stats.classifications[0].count
                ),
                ("Child", 1)
            );
            assert_eq!(stats.classifications.len(), 1);
            assert_eq!(stats.creators[0].count, 2);
            assert_eq!(stats.most_opened_assets.len(), 1);
            assert_eq!(stats.long_unseen_assets[0].id, "a");
            assert_eq!(stats.daily[0].asset_opens, 1);
        }
    }

    #[test]
    fn creators_ignore_assets_in_excluded_artist_folders() {
        let (_directory, library) = fixture();
        {
            let guard = library.connection().unwrap();
            let connection: &Connection = &guard;
            asset(connection, "kept", "normal");
            asset(connection, "excluded", "normal");
            connection
                .execute(
                    "INSERT INTO classification_entries(id,kind,name,parent_id,created_at) VALUES ('ai','root','ai',NULL,'2026-01-01')",
                    [],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO asset_classifications(asset_id,classification_id) VALUES ('excluded','ai')",
                    [],
                )
                .unwrap();
        }
        library.set_artist_excluded_folders(&["ai".into()]).unwrap();
        let creators = library.get_library_statistics().unwrap().creators;
        assert_eq!(creators.len(), 1);
        assert_eq!((creators[0].label.as_str(), creators[0].count), ("Creator", 1));
    }

    #[test]
    fn daily_rollups_count_opens_and_ignore_exposure() {
        let (_directory, library) = fixture();
        {
            let guard = library.connection().unwrap();
            let connection: &Connection = &guard;
            asset(connection, "a", "normal");
            connection.execute("INSERT INTO collections(id,name,created_at,updated_at) VALUES ('c','Collection','2026-01-01','2026-01-01')", []).unwrap();
            for day in ["2026-01-01T00:00:00Z", "2026-01-02T00:00:00Z"] {
                connection.execute("INSERT INTO collection_activity(collection_id,last_opened_at,open_count) VALUES ('c',?1,1)
                    ON CONFLICT(collection_id) DO UPDATE SET last_opened_at=excluded.last_opened_at,open_count=open_count+1", [day]).unwrap();
            }
            super::super::revisit::record_assets_exposed(
                connection,
                &["a".into()],
                "2026-01-01T00:00:00Z",
            )
            .unwrap();
            connection
                .execute(
                    "INSERT INTO activity_daily VALUES ('2000-01-01','asset',10)",
                    [],
                )
                .unwrap();
            super::super::revisit::record_asset_opened(connection, "a", "2026-01-01T00:00:00Z")
                .unwrap();
            let stats = inventory(connection).unwrap();
            assert_eq!(stats.most_opened_collections[0].count, 2);
            assert_eq!(
                (stats.daily[0].asset_opens, stats.daily[0].collection_opens),
                (1, 2)
            );
            assert_eq!(
                connection
                    .query_row::<i64, _, _>(
                        "SELECT COUNT(*) FROM activity_daily WHERE local_date='2000-01-01'",
                        [],
                        |row| row.get(0)
                    )
                    .unwrap(),
                0
            );
        }
    }

    #[test]
    fn migration_does_not_invent_daily_history_from_existing_counters() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("CREATE TABLE collections(id TEXT PRIMARY KEY);
            CREATE TABLE asset_activity(asset_id TEXT PRIMARY KEY, last_opened_at TEXT, open_count INTEGER DEFAULT 0, exposure_count INTEGER DEFAULT 0);
            INSERT INTO asset_activity VALUES ('a','2020-01-01T00:00:00Z',73,100);").unwrap();
        connection
            .execute_batch(include_str!("../../migrations/0042_statistics.sql"))
            .unwrap();
        assert_eq!(
            connection
                .query_row::<i64, _, _>("SELECT COUNT(*) FROM activity_daily", [], |row| row.get(0))
                .unwrap(),
            0
        );
        connection
            .execute(
                "UPDATE asset_activity SET exposure_count=101 WHERE asset_id='a'",
                [],
            )
            .unwrap();
        assert_eq!(
            connection
                .query_row::<i64, _, _>("SELECT COUNT(*) FROM activity_daily", [], |row| row.get(0))
                .unwrap(),
            0
        );
        connection
            .execute(
                "UPDATE asset_activity SET open_count=74 WHERE asset_id='a'",
                [],
            )
            .unwrap();
        assert_eq!(
            connection
                .query_row::<i64, _, _>("SELECT open_count FROM activity_daily", [], |row| row
                    .get(0))
                .unwrap(),
            1
        );
    }
}
