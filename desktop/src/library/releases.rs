//! Local, dated Home releases. The wishlist needs an account-scoped server
//! projection, so the pilot must not substitute the legacy local watch list.
use super::{local_root, open, CATALOG_ERROR};
use chrono::{Datelike, Local, NaiveDate};
use std::path::Path;

#[derive(Clone)]
pub struct Release {
    pub work_id: String,
    pub date: NaiveDate,
    pub title: String,
    pub kind: String,
    pub detail: String,
    pub source: String,
    pub interest: Option<(String, String)>, // Provider and cover key for a calendar title.
}

// Mirror committed_tracking and committed_release_schedule in cloud/collections.rs.
// Kakao is edition zero. When numbering restarts, sources have already been
// mapped to local numbers and the ownership table uses the full local range.
// Home compares against the owned count, not the highest owned volume.
const RELEASES: &str = "
    WITH watched AS (
        SELECT c.id, c.name, c.updated_at, r.min_volume, r.max_volume,
               coalesce(r.restart_numbering, 0) AS restart
        FROM collections c
        LEFT JOIN collection_volume_ranges r ON r.collection_id=c.id
        WHERE c.type='manga' AND c.legacy_kind IS NOT 'gacha'
          AND EXISTS (SELECT 1 FROM release_watch_subscriptions s
                      WHERE s.collection_id=c.id AND s.provider IN ('kakao','aladin'))
          AND EXISTS (SELECT 1 FROM collection_external_bindings b
                      WHERE b.collection_id=c.id AND b.provider='kakao')
    ), owned AS (
        SELECT w.id, count(*) AS total FROM watched w
        JOIN collection_volume_ownership o ON o.collection_id=w.id
        WHERE o.edition_index=0 AND (o.physical<>0 OR o.digital<>0)
          AND (w.restart OR w.min_volume IS NULL OR o.volume_number>=w.min_volume)
          AND (w.restart OR w.max_volume IS NULL OR o.volume_number<=w.max_volume)
        GROUP BY w.id
    ), dated AS (
        SELECT w.id, w.name, 'manga' AS kind, v.publication_date AS day,
               v.volume_number AS volume, w.updated_at
        FROM watched w
        JOIN collection_volume_sources v ON v.collection_id=w.id
        LEFT JOIN owned o ON o.id=w.id
        WHERE v.provider='kakao' AND v.publication_date IS NOT NULL
          AND v.volume_number BETWEEN 1 AND 999
          AND v.volume_number>coalesce(o.total, 0)
          AND (w.restart OR w.min_volume IS NULL OR v.volume_number>=w.min_volume)
          AND (w.max_volume IS NULL OR v.volume_number<=
               CASE WHEN w.restart THEN w.max_volume-coalesce(w.min_volume, 1)+1
                    ELSE w.max_volume END)
        UNION ALL
        SELECT id, name, type, release_date, NULL, updated_at
        FROM collections
        WHERE type IN ('game','movie') AND legacy_kind IS NOT 'gacha'
          AND length(release_date)=10 AND release_date<=?1
    )
    SELECT id, name, kind, day, volume FROM dated
    ORDER BY day, name, volume IS NULL, volume, updated_at DESC, id DESC";

pub fn read(root: &Path) -> Result<Vec<Release>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let mut stmt = conn.prepare(RELEASES).map_err(|_| CATALOG_ERROR)?;
    let today = Local::now().date_naive().to_string();
    let mut rows = stmt.query([today]).map_err(|_| CATALOG_ERROR)?;
    let mut releases = Vec::<Release>::new();
    while let Some(row) = rows.next().map_err(|_| CATALOG_ERROR)? {
        let day: String = row.get(3).map_err(|_| CATALOG_ERROR)?;
        let Ok(date) = NaiveDate::parse_from_str(&day, "%Y-%m-%d") else {
            continue;
        };
        if !(1..=9999).contains(&date.year()) {
            continue;
        }
        let title: String = row.get(1).map_err(|_| CATALOG_ERROR)?;
        let kind: String = row.get(2).map_err(|_| CATALOG_ERROR)?;
        let volume: Option<i64> = row.get(4).map_err(|_| CATALOG_ERROR)?;
        // As in pastReleaseRows, retain every volume, then omit duplicate
        // work-level dates. The query keeps each title and day together.
        if volume.is_none()
            && releases
                .last()
                .is_some_and(|r| r.date == date && r.title == title)
        {
            continue;
        }
        let (kind, source) = match kind.as_str() {
            "manga" => ("만화", "한국 정발"),
            "game" => ("게임", "컬렉션"),
            "movie" => ("영화", "컬렉션"),
            _ => continue,
        };
        releases.push(Release {
            work_id: row.get(0).map_err(|_| CATALOG_ERROR)?,
            title,
            date,
            kind: kind.into(),
            detail: volume.map(|v| format!("{v}권")).unwrap_or_default(),
            source: source.into(),
            interest: None,
        });
    }
    Ok(releases)
}
