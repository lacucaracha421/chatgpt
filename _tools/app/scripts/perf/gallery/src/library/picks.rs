//! Unrated local videos are opt-in through Today's Pick only.
use super::{checked_file, local_root, open, CATALOG_ERROR};
use std::{
    fs::File,
    path::{Path, PathBuf},
};

const CANDIDATES: &str = "
    WITH RECURSIVE under_etc(id) AS (
        SELECT id FROM classification_entries WHERE trim(name)='기타'
        UNION
        SELECT c.id FROM classification_entries c JOIN under_etc p ON c.parent_id=p.id
    ), folders(id) AS (
        SELECT id FROM classification_entries
        WHERE trim(name) IN ('실사','애니메이션') AND parent_id IN under_etc
        UNION
        SELECT c.id FROM classification_entries c JOIN folders p ON c.parent_id=p.id
    )
    SELECT a.id, a.content_hash, a.relative_path
    FROM video_assets v JOIN assets a ON a.id=v.asset_id
    WHERE a.status='normal' AND a.media_kind='video'
      AND a.import_source IS NOT 'favorite_cover' AND v.preparation_state='ready'
      AND typeof(v.duration_ms)='integer' AND v.duration_ms>0
      AND (v.duration_ms<=?1)=?2
      AND EXISTS (SELECT 1 FROM asset_classifications ac
                  WHERE ac.asset_id=a.id AND ac.classification_id IN folders)
    ORDER BY random()";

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

pub fn video(
    root: &Path,
    short: bool,
    seconds: i32,
    exclude: &[String],
) -> Result<Option<Video>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let mut statement = conn.prepare(CANDIDATES).map_err(|_| CATALOG_ERROR)?;
    let mut rows = statement
        .query(rusqlite::params![i64::from(seconds) * 1000, short])
        .map_err(|_| CATALOG_ERROR)?;
    let mut recent = None;
    while let Some(row) = rows.next().map_err(|_| CATALOG_ERROR)? {
        let id: String = row.get(0).map_err(|_| CATALOG_ERROR)?;
        let repeated = exclude.contains(&id);
        if repeated && recent.is_some() {
            continue;
        }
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
        if !direct(&assets) || !direct(&dir) || !direct(&path) {
            continue;
        }
        let Ok(file) = checked_file(&path) else {
            continue;
        };
        let candidate = Some((id, path, file));
        if !repeated {
            return Ok(candidate);
        }
        recent = candidate;
    }
    Ok(recent)
}
