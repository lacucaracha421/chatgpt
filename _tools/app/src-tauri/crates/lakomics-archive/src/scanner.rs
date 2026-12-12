use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};

use super::store::{now_iso, ArchiveScanReport};

const SAMPLE_BYTES: usize = 64 * 1024;

pub fn classify_extension(ext_lower: &str) -> Option<&'static str> {
    match ext_lower {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "jfif" | "avif" | "bmp" => Some("image"),
        "mp4" | "mov" | "webm" | "mkv" | "m4v" | "avi" => Some("video"),
        _ => None,
    }
}

pub fn mime_for_extension(ext_lower: &str) -> &'static str {
    match ext_lower {
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        _ => "application/octet-stream",
    }
}

pub fn is_symlink_or_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

/// Fast partial content fingerprint: SHA-256(size_le || head_64KiB || tail_64KiB).
/// Runs in <1ms even on 18+ GB video files.
pub fn compute_quick_fingerprint(path: &Path, byte_size: u64) -> Result<String, std::io::Error> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    hasher.update(byte_size.to_le_bytes());
    let mut buf = vec![0u8; SAMPLE_BYTES];
    let n = file.read(&mut buf)?;
    hasher.update(&buf[..n]);
    if byte_size > SAMPLE_BYTES as u64 {
        let tail_start = byte_size.saturating_sub(SAMPLE_BYTES as u64);
        file.seek(SeekFrom::Start(tail_start))?;
        let n2 = file.read(&mut buf)?;
        hasher.update(&buf[..n2]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

#[derive(Debug)]
struct ScannedFile {
    rel_path: String,
    folder_rel_path: String,
    file_name: String,
    media_kind: &'static str,
    extension: String,
    byte_size: i64,
    mtime_ms: i64,
    abs_path: PathBuf,
}

#[derive(Debug)]
struct ExistingItem {
    id: String,
    rel_path: String,
    byte_size: i64,
    mtime_ms: i64,
    quick_fingerprint: String,
    missing_since: Option<String>,
}

fn mtime_millis(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn walk_root(
    root: &Path,
    dir: &Path,
    rel_prefix: &str,
    files: &mut Vec<ScannedFile>,
    folders: &mut BTreeMap<String, (Option<String>, String)>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_symlink_or_reparse(&meta) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let rel = if rel_prefix.is_empty() {
            name.clone()
        } else {
            format!("{rel_prefix}/{name}")
        };
        if meta.is_dir() {
            let parent = if rel_prefix.is_empty() {
                None
            } else {
                Some(rel_prefix.to_string())
            };
            folders.insert(rel.clone(), (parent, name));
            walk_root(root, &path, &rel, files, folders);
        } else if meta.is_file() {
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let ext_lower = ext.to_lowercase();
            let Some(media_kind) = classify_extension(&ext_lower) else {
                continue;
            };
            files.push(ScannedFile {
                rel_path: rel,
                folder_rel_path: rel_prefix.to_string(),
                file_name: name,
                media_kind,
                extension: ext_lower,
                byte_size: meta.len() as i64,
                mtime_ms: mtime_millis(&meta),
                abs_path: path,
            });
        }
    }
}

pub fn scan_root(conn: &mut Connection, root_id: &str) -> Result<ArchiveScanReport, String> {
    let root_path_str: String = conn
        .query_row(
            "SELECT root_path FROM archive_roots WHERE id = ?1",
            [root_id],
            |row| row.get(0),
        )
        .map_err(|_| "등록된 서고 루트를 찾을 수 없습니다.".to_string())?;
    let root_path = PathBuf::from(&root_path_str);
    if !root_path.is_dir() {
        return Ok(ArchiveScanReport {
            root_id: root_id.to_string(),
            accessible: false,
            scanned_files: 0,
            added: 0,
            relinked: 0,
            updated: 0,
            removed: 0,
            folders: 0,
        });
    }

    let mut scanned_files = Vec::new();
    let mut scanned_folders = BTreeMap::new();
    walk_root(&root_path, &root_path, "", &mut scanned_files, &mut scanned_folders);

    // Load existing items for this root
    let existing: Vec<ExistingItem> = {
        let mut stmt = conn
            .prepare(
                "SELECT id, rel_path, byte_size, mtime_ms, quick_fingerprint, missing_since
                 FROM archive_items WHERE root_id = ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([root_id], |row| {
                Ok(ExistingItem {
                    id: row.get(0)?,
                    rel_path: row.get(1)?,
                    byte_size: row.get(2)?,
                    mtime_ms: row.get(3)?,
                    quick_fingerprint: row.get(4)?,
                    missing_since: row.get(5)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };

    let mut by_rel: HashMap<String, usize> = HashMap::with_capacity(existing.len());
    for (idx, item) in existing.iter().enumerate() {
        by_rel.insert(item.rel_path.clone(), idx);
    }

    let seen_rel: HashSet<&str> = scanned_files.iter().map(|f| f.rel_path.as_str()).collect();
    // Candidate pool for relinking moved/renamed files: existing items whose rel_path disappeared
    // and that already have a quick fingerprint (e.g. items with user metadata).
    let mut missing_by_fp: HashMap<(i64, String), Vec<usize>> = HashMap::new();
    let mut missing_sizes: HashSet<i64> = HashSet::new();
    let mut missing_indices: Vec<usize> = Vec::new();
    for (idx, item) in existing.iter().enumerate() {
        if !seen_rel.contains(item.rel_path.as_str()) {
            missing_indices.push(idx);
            if !item.quick_fingerprint.is_empty() {
                missing_sizes.insert(item.byte_size);
                missing_by_fp
                    .entry((item.byte_size, item.quick_fingerprint.clone()))
                    .or_default()
                    .push(idx);
            }
        }
    }

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let now = now_iso();
    let mut added = 0usize;
    let mut relinked = 0usize;
    let mut updated = 0usize;
    let mut claimed_missing: HashSet<usize> = HashSet::new();

    for file in &scanned_files {
        if let Some(&idx) = by_rel.get(&file.rel_path) {
            let ex = &existing[idx];
            if ex.byte_size == file.byte_size && ex.mtime_ms == file.mtime_ms {
                if ex.missing_since.is_some() {
                    tx.execute(
                        "UPDATE archive_items SET missing_since = NULL WHERE id = ?1",
                        [&ex.id],
                    )
                    .map_err(|e| e.to_string())?;
                }
                continue;
            }
            let fp = if ex.quick_fingerprint.is_empty() {
                String::new()
            } else {
                compute_quick_fingerprint(&file.abs_path, file.byte_size as u64)
                    .unwrap_or_else(|_| ex.quick_fingerprint.clone())
            };
            tx.execute(
                "UPDATE archive_items
                 SET byte_size = ?1, mtime_ms = ?2, quick_fingerprint = ?3,
                     media_kind = ?4, extension = ?5, missing_since = NULL
                 WHERE id = ?6",
                params![
                    file.byte_size,
                    file.mtime_ms,
                    fp,
                    file.media_kind,
                    file.extension,
                    ex.id
                ],
            )
            .map_err(|e| e.to_string())?;
            updated += 1;
            continue;
        }

        // New relative path: only read file bytes for fingerprinting when a disappeared item of the
        // exact same byte_size exists in this root (makes initial scans of 7,000+ files instant).
        let mut matched_idx = None;
        let mut computed_fp = String::new();
        if missing_sizes.contains(&file.byte_size) {
            if let Ok(fp) = compute_quick_fingerprint(&file.abs_path, file.byte_size as u64) {
                if let Some(candidates) = missing_by_fp.get_mut(&(file.byte_size, fp.clone())) {
                    while let Some(cidx) = candidates.pop() {
                        if !claimed_missing.contains(&cidx) {
                            matched_idx = Some(cidx);
                            break;
                        }
                    }
                }
                computed_fp = fp;
            }
        }
        if let Some(cidx) = matched_idx {
            claimed_missing.insert(cidx);
            let old = &existing[cidx];
            tx.execute(
                "UPDATE archive_items
                 SET rel_path = ?1, folder_rel_path = ?2, file_name = ?3,
                     media_kind = ?4, extension = ?5, mtime_ms = ?6, missing_since = NULL
                 WHERE id = ?7",
                params![
                    file.rel_path,
                    file.folder_rel_path,
                    file.file_name,
                    file.media_kind,
                    file.extension,
                    file.mtime_ms,
                    old.id
                ],
            )
            .map_err(|e| e.to_string())?;
            relinked += 1;
        } else {
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO archive_items (
                    id, root_id, rel_path, folder_rel_path, file_name, media_kind, extension,
                    byte_size, mtime_ms, quick_fingerprint
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    id,
                    root_id,
                    file.rel_path,
                    file.folder_rel_path,
                    file.file_name,
                    file.media_kind,
                    file.extension,
                    file.byte_size,
                    file.mtime_ms,
                    computed_fp
                ],
            )
            .map_err(|e| e.to_string())?;
            added += 1;
        }
    }

    // Remove unclaimed disappeared items that have no user metadata; mark metadata-bearing ones as missing
    let mut removed = 0usize;
    for idx in missing_indices {
        if claimed_missing.contains(&idx) {
            continue;
        }
        let ex = &existing[idx];
        let has_meta: bool = tx
            .query_row(
                "SELECT (favorite != 0 OR resume_ms > 0 OR last_viewed_at IS NOT NULL
                         OR EXISTS(SELECT 1 FROM archive_item_tags WHERE item_id = id))
                 FROM archive_items WHERE id = ?1",
                [&ex.id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            != 0;
        if has_meta {
            if ex.missing_since.is_none() {
                tx.execute(
                    "UPDATE archive_items SET missing_since = ?1 WHERE id = ?2",
                    params![now, ex.id],
                )
                .map_err(|e| e.to_string())?;
                removed += 1;
            }
        } else {
            tx.execute("DELETE FROM archive_items WHERE id = ?1", [&ex.id])
                .map_err(|e| e.to_string())?;
            removed += 1;
        }
    }

    // Recompute folder tree rows (preserving folder favorites & tags)
    let mut active_items_by_folder: HashMap<String, Vec<(String, i64, String)>> = HashMap::new();
    {
        let mut stmt = tx
            .prepare(
                "SELECT id, folder_rel_path, byte_size, media_kind
                 FROM archive_items
                 WHERE root_id = ?1 AND missing_since IS NULL
                 ORDER BY file_name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([root_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let (id, folder_rel, byte_size, media_kind) = row.map_err(|e| e.to_string())?;
            active_items_by_folder
                .entry(folder_rel)
                .or_default()
                .push((id, byte_size, media_kind));
        }
    }

    // Only keep folders that exist on disk and contain at least one direct or nested media item
    let mut direct_counts: HashMap<String, i64> = HashMap::new();
    let mut recursive_counts: HashMap<String, i64> = HashMap::new();
    let mut total_bytes_map: HashMap<String, i64> = HashMap::new();
    let mut cover_map: HashMap<String, String> = HashMap::new();

    for (folder_rel, list) in &active_items_by_folder {
        let count = list.len() as i64;
        let bytes: i64 = list.iter().map(|(_, b, _)| *b).sum();
        let best_cover = list
            .iter()
            .find(|(_, _, k)| k == "image")
            .or_else(|| list.first())
            .map(|(id, _, _)| id.clone());
        if !folder_rel.is_empty() {
            direct_counts.insert(folder_rel.clone(), count);
            let mut cur = folder_rel.as_str();
            loop {
                *recursive_counts.entry(cur.to_string()).or_insert(0) += count;
                *total_bytes_map.entry(cur.to_string()).or_insert(0) += bytes;
                if let Some(ref cover) = best_cover {
                    cover_map.entry(cur.to_string()).or_insert_with(|| cover.clone());
                }
                match cur.rsplit_once('/') {
                    Some((parent, _)) => cur = parent,
                    None => break,
                }
            }
        }
    }

    let mut active_folder_paths: HashSet<String> = HashSet::new();
    for (rel, (parent, name)) in &scanned_folders {
        let rec = *recursive_counts.get(rel).unwrap_or(&0);
        if rec == 0 {
            continue;
        }
        active_folder_paths.insert(rel.clone());
        let direct = *direct_counts.get(rel).unwrap_or(&0);
        let bytes = *total_bytes_map.get(rel).unwrap_or(&0);
        let cover = cover_map.get(rel).cloned();
        let existing_id: Option<String> = tx
            .query_row(
                "SELECT id FROM archive_folders WHERE root_id = ?1 AND rel_path = ?2",
                params![root_id, rel],
                |row| row.get(0),
            )
            .ok();
        if let Some(fid) = existing_id {
            tx.execute(
                "UPDATE archive_folders
                 SET parent_rel_path = ?1, name = ?2, direct_item_count = ?3,
                     recursive_item_count = ?4, total_bytes = ?5, cover_item_id = ?6,
                     missing_since = NULL
                 WHERE id = ?7",
                params![parent, name, direct, rec, bytes, cover, fid],
            )
            .map_err(|e| e.to_string())?;
        } else {
            let fid = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO archive_folders (
                    id, root_id, rel_path, parent_rel_path, name,
                    direct_item_count, recursive_item_count, total_bytes, cover_item_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![fid, root_id, rel, parent, name, direct, rec, bytes, cover],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    // Mark or delete vanished folders
    let all_db_folders: Vec<(String, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, rel_path FROM archive_folders WHERE root_id = ?1")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([root_id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?
    };
    for (fid, rel) in all_db_folders {
        if !active_folder_paths.contains(&rel) {
            let has_meta: bool = tx
                .query_row(
                    "SELECT (favorite != 0 OR EXISTS(SELECT 1 FROM archive_folder_tags WHERE folder_id = id))
                     FROM archive_folders WHERE id = ?1",
                    [&fid],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap_or(0)
                != 0;
            if has_meta {
                tx.execute(
                    "UPDATE archive_folders SET missing_since = COALESCE(missing_since, ?1) WHERE id = ?2",
                    params![now, fid],
                )
                .map_err(|e| e.to_string())?;
            } else {
                tx.execute("DELETE FROM archive_folders WHERE id = ?1", [&fid])
                    .map_err(|e| e.to_string())?;
            }
        }
    }

    tx.execute(
        "UPDATE archive_roots SET last_scanned_at = ?1 WHERE id = ?2",
        params![now, root_id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    if relinked > 0 || removed > 0 || updated > 0 {
        super::actions::invalidate_media_path_cache();
    }

    Ok(ArchiveScanReport {
        root_id: root_id.to_string(),
        accessible: true,
        scanned_files: scanned_files.len(),
        added,
        relinked,
        updated,
        removed,
        folders: active_folder_paths.len(),
    })
}
