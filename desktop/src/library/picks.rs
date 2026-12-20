//! Local video sources for Today's Pick and validated playback files.
use super::{checked_file, local_root, open, CATALOG_ERROR};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

// Keep the folder chooser and playback on the same defaults and video pool.
const VIDEO_POOL: &str = "
    WITH RECURSIVE under_etc(id) AS (
        SELECT id FROM classification_entries WHERE trim(name)='기타'
        UNION
        SELECT c.id FROM classification_entries c JOIN under_etc p ON c.parent_id=p.id
    ), defaults(id) AS (
        SELECT id FROM classification_entries
        WHERE trim(name) IN ('실사','애니메이션') AND parent_id IN under_etc
    ), videos AS (
        SELECT a.id, a.content_hash, a.relative_path, v.duration_ms
        FROM video_assets v JOIN assets a ON a.id=v.asset_id
        WHERE a.status='normal' AND a.media_kind='video'
          AND a.import_source IS NOT 'favorite_cover' AND v.preparation_state='ready'
          AND typeof(v.duration_ms)='integer' AND v.duration_ms>0
    )";

// Follow video memberships up to useful parents, then build breadcrumbs
// only from rooted classification trees.
pub fn video_folders(root: &Path) -> Result<Vec<(String, String, bool)>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let sql = format!(
        "{VIDEO_POOL}, used(id) AS (
            SELECT ac.classification_id FROM asset_classifications ac
            JOIN videos v ON v.id=ac.asset_id
            UNION
            SELECT c.parent_id FROM classification_entries c JOIN used u ON c.id=u.id
            WHERE c.parent_id IS NOT NULL
        ), paths(id, path) AS (
            SELECT id, name FROM classification_entries WHERE parent_id IS NULL
            UNION ALL
            SELECT c.id, p.path || ' › ' || c.name
            FROM classification_entries c JOIN paths p ON c.parent_id=p.id
        )
        SELECT c.id, p.path, c.id IN defaults
        FROM classification_entries c JOIN paths p ON p.id=c.id
        WHERE c.kind!='root' AND c.id IN used
        ORDER BY p.path COLLATE NOCASE, c.id"
    );
    let mut statement = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(|_| CATALOG_ERROR)?;
    rows.collect::<rusqlite::Result<_>>()
        .map_err(|_| CATALOG_ERROR.into())
}

type Video = (String, PathBuf, File);

// Check each component before canonicalization could follow a link off disk.
fn direct(path: &Path) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false; // FILE_ATTRIBUTE_REPARSE_POINT, including junctions.
        }
    }
    !meta.is_symlink()
}

pub(super) fn video_file(path: &Path) -> Option<File> {
    let dir = path.parent()?;
    if !direct(dir.parent()?) || !direct(dir) || !direct(path) {
        return None;
    }
    checked_file(path).ok()
}

/// Empty selection requests the defaults. A stale explicit ID never falls
/// back to another source. UNION and EXISTS deduplicate overlapping branches.
pub fn video_from(
    root: &Path,
    short: bool,
    seconds: i32,
    exclude: &[String],
    folders: &[String],
) -> Result<Option<Video>, String> {
    Ok(choices(root, short, seconds, exclude, folders, &[], 1)?.pop())
}

pub fn choices(
    root: &Path,
    short: bool,
    seconds: i32,
    recent: &[String],
    folders: &[String],
    excluded: &[String],
    limit: usize,
) -> Result<Vec<Video>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let sql = format!(
        "{VIDEO_POOL}, folders(id) AS (
            SELECT id FROM defaults WHERE json_array_length(?3)=0
            UNION
            SELECT id FROM classification_entries WHERE id IN (SELECT value FROM json_each(?3))
            UNION
            SELECT c.id FROM classification_entries c JOIN folders p ON c.parent_id=p.id
        )
        SELECT v.id, v.content_hash, v.relative_path FROM videos v
        WHERE (v.duration_ms<=?1)=?2
          AND EXISTS (SELECT 1 FROM asset_classifications ac
                      WHERE ac.asset_id=v.id AND ac.classification_id IN folders)
          AND v.id NOT IN (SELECT value FROM json_each(?4))
        ORDER BY v.id=?6, v.id IN (SELECT value FROM json_each(?5)), random()"
    );
    let mut statement = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let selected = serde_json::to_string(folders).map_err(|_| CATALOG_ERROR)?;
    let mut rows = statement
        .query(rusqlite::params![
            i64::from(seconds) * 1000,
            short,
            selected,
            serde_json::to_string(excluded).map_err(|_| CATALOG_ERROR)?,
            serde_json::to_string(recent).map_err(|_| CATALOG_ERROR)?,
            recent.last().map_or("", String::as_str)
        ])
        .map_err(|_| CATALOG_ERROR)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().map_err(|_| CATALOG_ERROR)? {
        let id: String = row.get(0).map_err(|_| CATALOG_ERROR)?;
        let hash: String = row.get(1).map_err(|_| CATALOG_ERROR)?;
        let relative: String = row.get(2).map_err(|_| CATALOG_ERROR)?;
        if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let Some((_, ext @ ("mp4" | "webm" | "mov"))) = relative.rsplit_once('.') else {
            continue;
        };
        let prefix = &hash[..2];
        let filename = format!("{hash}.{ext}");
        if relative != format!("assets/{prefix}/{filename}") {
            continue;
        }
        let assets = root.join("assets");
        let dir = assets.join(prefix);
        let path = dir.join(filename);
        let Some(file) = video_file(&path) else {
            continue;
        };
        result.push((id, path, file));
        if result.len() >= limit {
            break;
        }
    }
    Ok(result)
}
