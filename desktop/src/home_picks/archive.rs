//! Resolve only items still present in the local Archive index. Keep Archive
//! IDs separate from asset IDs all the way through playback and favorites.
use super::{Path, PathBuf};
use app_lib::archive as api;
use rusqlite::{Connection, params};
use std::fs::File;

pub(super) fn roots(root: &Path) -> Vec<(String, String, bool)> {
    let Ok(db) = index(root) else {
        return Vec::new();
    };
    api::list_roots(&db)
        .unwrap_or_default()
        .into_iter()
        .map(|r| {
            (
                format!("archive:{}", r.id),
                format!(
                    "서고  ›  {}{}",
                    r.name,
                    if r.accessible { "" } else { " · 오프라인" }
                ),
                true,
            )
        })
        .collect()
}
fn index(root: &Path) -> Result<Connection, String> {
    if !root.join(".cache/archive.sqlite").is_file() {
        return Err("서고 없음".into());
    }
    api::open_archive_db(root)
}
fn file(root: &Path, id: &str) -> Option<(String, PathBuf, File)> {
    let path = PathBuf::from(api::resolve_item_open_path(root, id).ok()?)
        .canonicalize()
        .ok()?;
    crate::drop_preview::video_path(&path)?;
    let guard = crate::library::checked_file(&path).ok()?;
    Some((format!("archive:{id}"), path, guard))
}

pub(super) fn choices(
    root: &Path,
    short: bool,
    seconds: i32,
    recent: &[String],
    folders: &[String],
    excluded: &[String],
    limit: usize,
    history: Option<&str>,
    probe: bool,
) -> Result<Vec<(String, PathBuf, File)>, String> {
    let Ok(db) = index(root) else {
        return Ok(vec![]);
    };
    let roots: Vec<_> = folders
        .iter()
        .filter_map(|f| f.strip_prefix("archive:"))
        .collect();
    if !folders.is_empty() && roots.is_empty() {
        return Ok(vec![]);
    }
    let selected = serde_json::json!(roots).to_string();
    let fail = |_: rusqlite::Error| "서고 영상 조회 실패".to_owned();
    const WHERE: &str = "media_kind='video' AND missing_since IS NULL
       AND (json_array_length(?1)=0 OR root_id IN (SELECT value FROM json_each(?1)))";
    if probe && history.is_none() {
        let mut stmt=db.prepare(&format!("SELECT id FROM archive_items WHERE {WHERE} AND coalesce(duration_ms,0)<=0 ORDER BY random() LIMIT 6")).map_err(fail)?;
        let ids = stmt
            .query_map([&selected], |r| r.get(0))
            .map_err(fail)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(fail)?;
        if !ids.is_empty() {
            let _ = api::probe_video_items(root, &ids);
        }
    }
    let mut stmt = db
        .prepare(&format!(
            "SELECT id FROM archive_items WHERE {WHERE}
        AND duration_ms>0 AND (duration_ms<=?2)=?3
        AND ('archive:'||id) NOT IN (SELECT value FROM json_each(?4))
        AND (?5 IS NULL OR ('archive:'||id)=?5)
        ORDER BY ('archive:'||id) IN (SELECT value FROM json_each(?6)), random() LIMIT ?7"
        ))
        .map_err(fail)?;
    let ids = stmt
        .query_map(
            params![
                selected,
                i64::from(seconds) * 1000,
                short,
                serde_json::json!(excluded).to_string(),
                history,
                serde_json::json!(recent).to_string(),
                limit as i64 + 12
            ],
            |r| r.get::<_, String>(0),
        )
        .map_err(fail)?;
    Ok(ids
        .flatten()
        .filter_map(|id| file(root, &id))
        .take(limit)
        .collect())
}
pub(super) fn info(root: &Path, id: &str) -> Option<(String, bool, i32)> {
    index(root).ok()?.query_row("SELECT file_name,favorite,duration_ms FROM archive_items WHERE id=?1 AND missing_since IS NULL AND media_kind='video'",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get::<_,i64>(2)?.min(i32::MAX as i64) as i32))).ok()
}
pub(super) fn like(root: &Path, id: &str, liked: bool) -> Result<(), String> {
    let db = index(root)?;
    api::set_items_favorite(&db, &[id.to_string()], liked)
}
