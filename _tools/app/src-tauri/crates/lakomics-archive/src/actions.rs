use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
};

use rusqlite::OptionalExtension;

use super::{
    scanner::{is_symlink_or_reparse, mime_for_extension, scan_root},
    store::{
        archive_thumbs_dir, cleanup_unused_tags, normalize_display_path, open_archive_db,
        ArchiveTrashResult,
    },
};

pub struct ArchiveMediaFile {
    pub file: File,
    pub length: u64,
    pub mime: &'static str,
    pub media_kind: String,
}

/// Resolve `rel_path` strictly inside `root_path`, rejecting traversal, absolute segments,
/// and symlinks/reparse points.
pub fn resolve_safe_path(root_path: &Path, rel_path: &str) -> Result<PathBuf, String> {
    let canonical_root =
        fs::canonicalize(root_path).map_err(|_| "루트 폴더에 접근할 수 없습니다.".to_string())?;
    if rel_path.is_empty() {
        return Ok(canonical_root);
    }
    let rel = Path::new(rel_path);
    if rel.is_absolute() {
        return Err("잘못된 경로입니다.".into());
    }
    let mut current = canonical_root.clone();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => {
                current.push(seg);
                let meta = fs::symlink_metadata(&current)
                    .map_err(|_| "파일 또는 폴더를 찾을 수 없습니다.".to_string())?;
                if is_symlink_or_reparse(&meta) {
                    return Err("심볼릭 링크는 허용되지 않습니다.".into());
                }
            }
            Component::CurDir => {}
            _ => return Err("허용되지 않는 경로입니다.".into()),
        }
    }
    let canonical =
        fs::canonicalize(&current).map_err(|_| "파일 또는 폴더를 찾을 수 없습니다.".to_string())?;
    if !canonical.starts_with(&canonical_root) {
        return Err("루트 폴더 밖의 경로입니다.".into());
    }
    Ok(canonical)
}

const MEDIA_PATH_CACHE_ENTRIES: usize = 128;

#[derive(Clone)]
struct CachedMediaPath {
    abs_path: PathBuf,
    media_kind: String,
    mime: &'static str,
}

struct MediaPathCache {
    entries: HashMap<(PathBuf, String), CachedMediaPath>,
    order: VecDeque<(PathBuf, String)>,
}

impl MediaPathCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn get(&mut self, key: &(PathBuf, String)) -> Option<CachedMediaPath> {
        let entry = self.entries.get(key)?.clone();
        self.order.retain(|candidate| candidate != key);
        self.order.push_back(key.clone());
        Some(entry)
    }

    fn insert(&mut self, key: (PathBuf, String), value: CachedMediaPath) {
        self.order.retain(|candidate| candidate != &key);
        while self.entries.len() >= MEDIA_PATH_CACHE_ENTRIES {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, value);
    }

    fn remove(&mut self, key: &(PathBuf, String)) {
        self.entries.remove(key);
        self.order.retain(|candidate| candidate != key);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

fn media_path_cache() -> &'static Mutex<MediaPathCache> {
    static CACHE: OnceLock<Mutex<MediaPathCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(MediaPathCache::new()))
}

pub(crate) fn invalidate_media_path_cache() {
    if let Ok(mut cache) = media_path_cache().lock() {
        cache.clear();
    }
}

pub fn resolve_item_media(library_root: &Path, item_id: &str) -> Result<ArchiveMediaFile, String> {
    let cache_key = (library_root.to_path_buf(), item_id.to_owned());
    let cached = media_path_cache()
        .lock()
        .ok()
        .and_then(|mut cache| cache.get(&cache_key));
    if let Some(entry) = cached {
        if let Ok(file) = File::open(&entry.abs_path) {
            if let Ok(meta) = file.metadata() {
                return Ok(ArchiveMediaFile {
                    file,
                    length: meta.len(),
                    mime: entry.mime,
                    media_kind: entry.media_kind,
                });
            }
        }
        if let Ok(mut cache) = media_path_cache().lock() {
            cache.remove(&cache_key);
        }
    }

    let conn = open_archive_db(library_root)?;
    let row: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT r.root_path, i.rel_path, i.media_kind, i.extension
             FROM archive_items i
             JOIN archive_roots r ON r.id = i.root_id
             WHERE i.id = ?1 AND i.missing_since IS NULL",
            [item_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    drop(conn);

    let (root_path, rel_path, media_kind, extension) =
        row.ok_or_else(|| "not_found".to_string())?;
    let abs_path = resolve_safe_path(Path::new(&root_path), &rel_path)?;
    let file = File::open(&abs_path).map_err(|_| "not_found".to_string())?;
    let length = file.metadata().map_err(|_| "not_found".to_string())?.len();
    let mime = mime_for_extension(&extension);
    if let Ok(mut cache) = media_path_cache().lock() {
        cache.insert(
            cache_key,
            CachedMediaPath {
                abs_path,
                media_kind: media_kind.clone(),
                mime,
            },
        );
    }
    Ok(ArchiveMediaFile {
        file,
        length,
        mime,
        media_kind,
    })
}

pub fn resolve_item_open_path(library_root: &Path, item_id: &str) -> Result<String, String> {
    let conn = open_archive_db(library_root)?;
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT r.root_path, i.rel_path
             FROM archive_items i
             JOIN archive_roots r ON r.id = i.root_id
             WHERE i.id = ?1 AND i.missing_since IS NULL",
            [item_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let (root_path, rel_path) = row.ok_or_else(|| "항목을 찾을 수 없습니다.".to_string())?;
    let abs = resolve_safe_path(Path::new(&root_path), &rel_path)?;
    Ok(normalize_display_path(&abs))
}

pub fn resolve_folder_open_path(
    library_root: &Path,
    root_id: &str,
    folder_rel_path: Option<&str>,
) -> Result<String, String> {
    let conn = open_archive_db(library_root)?;
    let root_path: Option<String> = conn
        .query_row(
            "SELECT root_path FROM archive_roots WHERE id = ?1",
            [root_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let root_path = root_path.ok_or_else(|| "루트를 찾을 수 없습니다.".to_string())?;
    let abs = resolve_safe_path(Path::new(&root_path), folder_rel_path.unwrap_or(""))?;
    Ok(normalize_display_path(&abs))
}

pub fn trash_entries<F>(
    library_root: &Path,
    item_ids: &[String],
    folder_ids: &[String],
    trash_fn: F,
) -> Result<ArchiveTrashResult, String>
where
    F: Fn(&Path) -> Result<(), String>,
{
    let mut conn = open_archive_db(library_root)?;
    let thumbs_dir = archive_thumbs_dir(library_root);
    let mut trashed_items = 0usize;
    let mut trashed_folders = 0usize;
    let mut failures = Vec::new();
    let mut touched_roots: HashSet<String> = HashSet::new();

    for item_id in item_ids {
        let row: Option<(String, String, String, String)> = conn
            .query_row(
                "SELECT i.root_id, r.root_path, i.rel_path, i.file_name
                 FROM archive_items i
                 JOIN archive_roots r ON r.id = i.root_id
                 WHERE i.id = ?1",
                [item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((root_id, root_path, rel_path, file_name)) = row else {
            continue;
        };
        let abs = match resolve_safe_path(Path::new(&root_path), &rel_path) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{file_name}: {e}"));
                continue;
            }
        };
        match trash_fn(&abs) {
            Ok(()) => {
                let _ = conn.execute("DELETE FROM archive_items WHERE id = ?1", [item_id]);
                let _ = fs::remove_file(thumbs_dir.join(format!("{item_id}.jpg")));
                let _ = fs::remove_file(thumbs_dir.join(format!("{item_id}.webp")));
                touched_roots.insert(root_id);
                trashed_items += 1;
            }
            Err(e) => failures.push(format!("{file_name}: {e}")),
        }
    }

    for folder_id in folder_ids {
        let row: Option<(String, String, String, String)> = conn
            .query_row(
                "SELECT f.root_id, r.root_path, f.rel_path, f.name
                 FROM archive_folders f
                 JOIN archive_roots r ON r.id = f.root_id
                 WHERE f.id = ?1",
                [folder_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((root_id, root_path, rel_path, name)) = row else {
            continue;
        };
        if rel_path.is_empty() {
            failures.push(format!(
                "{name}: 루트 폴더 자체는 휴지통으로 보낼 수 없습니다."
            ));
            continue;
        }
        let abs = match resolve_safe_path(Path::new(&root_path), &rel_path) {
            Ok(p) => p,
            Err(e) => {
                failures.push(format!("{name}: {e}"));
                continue;
            }
        };
        match trash_fn(&abs) {
            Ok(()) => {
                let prefix = format!("{rel_path}/%");
                let child_ids: Vec<String> = conn
                    .prepare(
                        "SELECT id FROM archive_items
                         WHERE root_id = ?1 AND (folder_rel_path = ?2 OR folder_rel_path LIKE ?3)",
                    )
                    .ok()
                    .map(|mut stmt| {
                        stmt.query_map(rusqlite::params![root_id, rel_path, prefix], |r| r.get(0))
                            .ok()
                            .map(|rows| rows.filter_map(Result::ok).collect())
                            .unwrap_or_default()
                    })
                    .unwrap_or_default();
                let _ = conn.execute(
                    "DELETE FROM archive_items
                     WHERE root_id = ?1 AND (folder_rel_path = ?2 OR folder_rel_path LIKE ?3)",
                    rusqlite::params![root_id, rel_path, prefix],
                );
                let _ = conn.execute(
                    "DELETE FROM archive_folders
                     WHERE root_id = ?1 AND (rel_path = ?2 OR rel_path LIKE ?3)",
                    rusqlite::params![root_id, rel_path, prefix],
                );
                for cid in child_ids {
                    let _ = fs::remove_file(thumbs_dir.join(format!("{cid}.jpg")));
                    let _ = fs::remove_file(thumbs_dir.join(format!("{cid}.webp")));
                }
                touched_roots.insert(root_id);
                trashed_folders += 1;
            }
            Err(e) => failures.push(format!("{name}: {e}")),
        }
    }

    let _ = cleanup_unused_tags(&conn);
    if trashed_items > 0 || trashed_folders > 0 {
        invalidate_media_path_cache();
    }
    for root_id in touched_roots {
        let _ = scan_root(&mut conn, &root_id);
    }

    Ok(ArchiveTrashResult {
        trashed_items,
        trashed_folders,
        failures,
    })
}
