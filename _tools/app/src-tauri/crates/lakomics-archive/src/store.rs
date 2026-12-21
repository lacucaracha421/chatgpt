use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::Duration,
};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::{actions::resolve_safe_path, scanner::compute_quick_fingerprint};

pub const ARCHIVE_DB_REL: &str = ".cache/archive.sqlite";
pub const ARCHIVE_THUMBS_REL: &str = ".cache/archive-thumbs";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveRoot {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub sort_order: i64,
    pub created_at: String,
    pub last_scanned_at: Option<String>,
    pub accessible: bool,
    pub item_count: i64,
    pub folder_count: i64,
    pub total_bytes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveFolder {
    pub id: String,
    pub root_id: String,
    pub rel_path: String,
    pub parent_rel_path: Option<String>,
    pub name: String,
    pub direct_item_count: i64,
    pub recursive_item_count: i64,
    pub total_bytes: i64,
    pub cover_item_id: Option<String>,
    pub favorite: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveItem {
    pub id: String,
    pub root_id: String,
    pub rel_path: String,
    pub folder_rel_path: String,
    pub file_name: String,
    pub media_kind: String,
    pub extension: String,
    pub byte_size: i64,
    pub mtime_ms: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub favorite: bool,
    pub last_viewed_at: Option<String>,
    pub resume_ms: i64,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveTagCount {
    pub name: String,
    pub item_count: i64,
    pub folder_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveQuery {
    pub root_id: Option<String>,
    pub folder_rel_path: Option<String>,
    pub recursive: bool,
    pub scope: Option<String>, // "folder" | "favorites" | "recent" | "tag"
    pub tag: Option<String>,
    pub media_kind: Option<String>, // "all" | "image" | "video"
    pub search: Option<String>,
    #[serde(default)]
    pub favorite_only: bool,
    #[serde(default)]
    pub untagged_only: bool,
    #[serde(default)]
    pub condition: Option<String>, // "resume" | "large" | "recent30"
    pub sort: Option<String>,      // "name" | "mtime" | "size" | "duration" | "recent"
    pub direction: Option<String>, // "asc" | "desc"
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveListing {
    pub folders: Vec<ArchiveFolder>,
    pub items: Vec<ArchiveItem>,
    pub total_items: i64,
    pub root_accessible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveScanReport {
    pub root_id: String,
    pub accessible: bool,
    pub scanned_files: usize,
    pub added: usize,
    pub relinked: usize,
    pub updated: usize,
    pub removed: usize,
    pub folders: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveTrashResult {
    pub trashed_items: usize,
    pub trashed_folders: usize,
    pub failures: Vec<String>,
}

pub fn archive_db_path(library_root: &Path) -> PathBuf {
    library_root.join(ARCHIVE_DB_REL)
}

pub fn archive_thumbs_dir(library_root: &Path) -> PathBuf {
    library_root.join(ARCHIVE_THUMBS_REL)
}

pub fn open_archive_db(library_root: &Path) -> Result<Connection, String> {
    static INITIALIZED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    let db_path = archive_db_path(library_root);
    let initialized = INITIALIZED.get_or_init(|| Mutex::new(HashSet::new()));
    let needs_init = !initialized
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains(&db_path)
        || !db_path.exists();

    if needs_init {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("서고 캐시 폴더를 만들지 못했습니다: {e}"))?;
        }
    }
    let conn = Connection::open(&db_path).map_err(|e| format!("서고 DB를 열지 못했습니다: {e}"))?;
    conn.busy_timeout(Duration::from_secs(10))
        .map_err(|e| format!("서고 DB 설정 실패: {e}"))?;
    if !needs_init {
        conn.execute_batch(
            "PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| format!("서고 DB 설정 실패: {e}"))?;
        return Ok(conn);
    }
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS archive_roots (
             id TEXT PRIMARY KEY,
             name TEXT NOT NULL,
             root_path TEXT NOT NULL UNIQUE,
             sort_order INTEGER NOT NULL DEFAULT 0,
             created_at TEXT NOT NULL,
             last_scanned_at TEXT
         );
         CREATE TABLE IF NOT EXISTS archive_folders (
             id TEXT PRIMARY KEY,
             root_id TEXT NOT NULL REFERENCES archive_roots(id) ON DELETE CASCADE,
             rel_path TEXT NOT NULL,
             parent_rel_path TEXT,
             name TEXT NOT NULL,
             direct_item_count INTEGER NOT NULL DEFAULT 0,
             recursive_item_count INTEGER NOT NULL DEFAULT 0,
             total_bytes INTEGER NOT NULL DEFAULT 0,
             cover_item_id TEXT,
             favorite INTEGER NOT NULL DEFAULT 0,
             missing_since TEXT,
             UNIQUE(root_id, rel_path)
         );
         CREATE INDEX IF NOT EXISTS idx_archive_folders_parent
             ON archive_folders(root_id, parent_rel_path);
         CREATE TABLE IF NOT EXISTS archive_items (
             id TEXT PRIMARY KEY,
             root_id TEXT NOT NULL REFERENCES archive_roots(id) ON DELETE CASCADE,
             rel_path TEXT NOT NULL,
             folder_rel_path TEXT NOT NULL,
             file_name TEXT NOT NULL,
             media_kind TEXT NOT NULL,
             extension TEXT NOT NULL,
             byte_size INTEGER NOT NULL,
             mtime_ms INTEGER NOT NULL,
             quick_fingerprint TEXT NOT NULL,
             width INTEGER,
             height INTEGER,
             duration_ms INTEGER,
             favorite INTEGER NOT NULL DEFAULT 0,
             last_viewed_at TEXT,
             resume_ms INTEGER NOT NULL DEFAULT 0,
             missing_since TEXT,
             UNIQUE(root_id, rel_path)
         );
         CREATE INDEX IF NOT EXISTS idx_archive_items_folder
             ON archive_items(root_id, folder_rel_path);
         CREATE INDEX IF NOT EXISTS idx_archive_items_fp
             ON archive_items(root_id, byte_size, quick_fingerprint);
         CREATE INDEX IF NOT EXISTS idx_archive_items_recent
             ON archive_items(last_viewed_at DESC);
         CREATE TABLE IF NOT EXISTS archive_tags (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             name TEXT NOT NULL UNIQUE COLLATE NOCASE
         );
         CREATE TABLE IF NOT EXISTS archive_item_tags (
             item_id TEXT NOT NULL REFERENCES archive_items(id) ON DELETE CASCADE,
             tag_id INTEGER NOT NULL REFERENCES archive_tags(id) ON DELETE CASCADE,
             PRIMARY KEY(item_id, tag_id)
         );
         CREATE INDEX IF NOT EXISTS idx_archive_item_tags_tag
             ON archive_item_tags(tag_id, item_id);
         CREATE TABLE IF NOT EXISTS archive_folder_tags (
             folder_id TEXT NOT NULL REFERENCES archive_folders(id) ON DELETE CASCADE,
             tag_id INTEGER NOT NULL REFERENCES archive_tags(id) ON DELETE CASCADE,
             PRIMARY KEY(folder_id, tag_id)
         );
         CREATE INDEX IF NOT EXISTS idx_archive_folder_tags_tag
             ON archive_folder_tags(tag_id, folder_id);",
    )
    .map_err(|e| format!("서고 DB 초기화 실패: {e}"))?;
    initialized
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(db_path);
    Ok(conn)
}

pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{secs}")
}

pub fn normalize_display_path(path: &Path) -> String {
    let s = path.to_string_lossy().into_owned();
    #[cfg(windows)]
    {
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{stripped}");
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return stripped.to_owned();
        }
    }
    s
}

pub fn add_root(conn: &Connection, raw_path: &Path, name: Option<&str>) -> Result<ArchiveRoot, String> {
    let canonical = fs::canonicalize(raw_path)
        .map_err(|e| format!("폴더에 접근할 수 없습니다: {e}"))?;
    if !canonical.is_dir() {
        return Err("폴더만 등록할 수 있습니다.".into());
    }
    let normalized = normalize_display_path(&canonical);
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM archive_roots WHERE root_path = ?1",
            [&normalized],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(existing_id) = existing {
        return get_root(conn, &existing_id)?
            .ok_or_else(|| "이미 등록된 폴더를 찾지 못했습니다.".into());
    }
    let display_name = name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| {
            canonical
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| normalized.clone())
        });
    let next_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM archive_roots",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let id = uuid::Uuid::new_v4().to_string();
    let created_at = now_iso();
    conn.execute(
        "INSERT INTO archive_roots (id, name, root_path, sort_order, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, display_name, normalized, next_order, created_at],
    )
    .map_err(|e| format!("서고 루트를 등록하지 못했습니다: {e}"))?;
    get_root(conn, &id)?.ok_or_else(|| "등록한 루트를 찾지 못했습니다.".into())
}

pub fn rename_root(conn: &Connection, root_id: &str, name: &str) -> Result<ArchiveRoot, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("이름을 입력해 주세요.".into());
    }
    let changed = conn
        .execute(
            "UPDATE archive_roots SET name = ?1 WHERE id = ?2",
            params![trimmed, root_id],
        )
        .map_err(|e| e.to_string())?;
    if changed == 0 {
        return Err("서고 루트를 찾을 수 없습니다.".into());
    }
    get_root(conn, root_id)?.ok_or_else(|| "서고 루트를 찾을 수 없습니다.".into())
}

pub fn remove_root(conn: &Connection, library_root: &Path, root_id: &str) -> Result<(), String> {
    let mut stmt = conn
        .prepare("SELECT id FROM archive_items WHERE root_id = ?1")
        .map_err(|e| e.to_string())?;
    let item_ids: Vec<String> = stmt
        .query_map([root_id], |row| row.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    drop(stmt);
    conn.execute("DELETE FROM archive_roots WHERE id = ?1", [root_id])
        .map_err(|e| e.to_string())?;
    let _ = cleanup_unused_tags(conn);
    let thumbs_dir = archive_thumbs_dir(library_root);
    for id in item_ids {
        let _ = fs::remove_file(thumbs_dir.join(format!("{id}.jpg")));
        let _ = fs::remove_file(thumbs_dir.join(format!("{id}.webp")));
    }
    super::actions::invalidate_media_path_cache();
    Ok(())
}

pub fn get_root(conn: &Connection, root_id: &str) -> Result<Option<ArchiveRoot>, String> {
    conn.query_row(
        "SELECT r.id, r.name, r.root_path, r.sort_order, r.created_at, r.last_scanned_at,
                (SELECT COUNT(*) FROM archive_items i WHERE i.root_id = r.id AND i.missing_since IS NULL),
                (SELECT COUNT(*) FROM archive_folders f WHERE f.root_id = r.id AND f.missing_since IS NULL),
                (SELECT COALESCE(SUM(i.byte_size), 0) FROM archive_items i WHERE i.root_id = r.id AND i.missing_since IS NULL)
         FROM archive_roots r
         WHERE r.id = ?1",
        [root_id],
        |row| {
            let root_path: String = row.get(2)?;
            let accessible = Path::new(&root_path).is_dir();
            Ok(ArchiveRoot {
                id: row.get(0)?,
                name: row.get(1)?,
                root_path,
                sort_order: row.get(3)?,
                created_at: row.get(4)?,
                last_scanned_at: row.get(5)?,
                accessible,
                item_count: row.get(6)?,
                folder_count: row.get(7)?,
                total_bytes: row.get(8)?,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn list_roots(conn: &Connection) -> Result<Vec<ArchiveRoot>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.name, r.root_path, r.sort_order, r.created_at, r.last_scanned_at,
                    (SELECT COUNT(*) FROM archive_items i WHERE i.root_id = r.id AND i.missing_since IS NULL),
                    (SELECT COUNT(*) FROM archive_folders f WHERE f.root_id = r.id AND f.missing_since IS NULL),
                    (SELECT COALESCE(SUM(i.byte_size), 0) FROM archive_items i WHERE i.root_id = r.id AND i.missing_since IS NULL)
             FROM archive_roots r
             ORDER BY r.sort_order ASC, r.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            let root_path: String = row.get(2)?;
            let accessible = Path::new(&root_path).is_dir();
            Ok(ArchiveRoot {
                id: row.get(0)?,
                name: row.get(1)?,
                root_path,
                sort_order: row.get(3)?,
                created_at: row.get(4)?,
                last_scanned_at: row.get(5)?,
                accessible,
                item_count: row.get(6)?,
                folder_count: row.get(7)?,
                total_bytes: row.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn list_root_folders(conn: &Connection, root_id: &str) -> Result<Vec<ArchiveFolder>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, root_id, rel_path, parent_rel_path, name,
                    direct_item_count, recursive_item_count, total_bytes, cover_item_id, favorite
             FROM archive_folders
             WHERE root_id = ?1 AND missing_since IS NULL
             ORDER BY rel_path COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let mut folders: Vec<ArchiveFolder> = stmt
        .query_map([root_id], |row| {
            Ok(ArchiveFolder {
                id: row.get(0)?,
                root_id: row.get(1)?,
                rel_path: row.get(2)?,
                parent_rel_path: row.get(3)?,
                name: row.get(4)?,
                direct_item_count: row.get(5)?,
                recursive_item_count: row.get(6)?,
                total_bytes: row.get(7)?,
                cover_item_id: row.get(8)?,
                favorite: row.get::<_, i64>(9)? != 0,
                tags: Vec::new(),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    attach_folder_tags(conn, &mut folders)?;
    Ok(folders)
}

pub fn list_tags(conn: &Connection) -> Result<Vec<ArchiveTagCount>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.name,
                    (SELECT COUNT(*) FROM archive_item_tags it
                     JOIN archive_items i ON i.id = it.item_id
                     WHERE it.tag_id = t.id AND i.missing_since IS NULL),
                    (SELECT COUNT(*) FROM archive_folder_tags ft
                     JOIN archive_folders f ON f.id = ft.folder_id
                     WHERE ft.tag_id = t.id AND f.missing_since IS NULL)
             FROM archive_tags t
             ORDER BY t.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(ArchiveTagCount {
                name: row.get(0)?,
                item_count: row.get(1)?,
                folder_count: row.get(2)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|t| t.item_count > 0 || t.folder_count > 0)
        .collect())
}

pub fn query_listing(conn: &Connection, query: &ArchiveQuery) -> Result<ArchiveListing, String> {
    let scope = query.scope.as_deref().unwrap_or("folder");
    let root_accessible = match query.root_id.as_deref() {
        Some(rid) => conn
            .query_row(
                "SELECT root_path FROM archive_roots WHERE id = ?1",
                [rid],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some_and(|root_path| Path::new(&root_path).is_dir()),
        None => true,
    };
    let search_needle = query
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", s.to_lowercase()));
    let media_kind = query
        .media_kind
        .as_deref()
        .filter(|k| *k == "image" || *k == "video");
    let tag_filter = query
        .tag
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    // 1. Folders section
    let mut folders = if scope == "favorites" {
        query_favorite_folders(conn, search_needle.as_deref())?
    } else if scope == "tag" {
        if let Some(tag) = tag_filter {
            query_tagged_folders(conn, tag, search_needle.as_deref())?
        } else {
            Vec::new()
        }
    } else if scope == "folder" && !query.recursive {
        if let Some(rid) = query.root_id.as_deref() {
            let parent = query.folder_rel_path.as_deref().unwrap_or("");
            query_child_folders(conn, rid, parent, search_needle.as_deref())?
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };
    attach_folder_tags(conn, &mut folders)?;

    // 2. Items section
    let mut clauses = vec!["i.missing_since IS NULL".to_string()];
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    match scope {
        "favorites" => clauses.push("i.favorite = 1".to_string()),
        "recent" => clauses.push("i.last_viewed_at IS NOT NULL".to_string()),
        "tag" => {
            if let Some(tag) = tag_filter {
                clauses.push(
                    "(EXISTS (SELECT 1 FROM archive_item_tags it JOIN archive_tags t ON t.id = it.tag_id WHERE it.item_id = i.id AND t.name = ? COLLATE NOCASE)
                      OR EXISTS (SELECT 1 FROM archive_folder_tags ft JOIN archive_tags t ON t.id = ft.tag_id JOIN archive_folders f ON f.id = ft.folder_id WHERE f.root_id = i.root_id AND (i.folder_rel_path = f.rel_path OR i.folder_rel_path LIKE f.rel_path || '/%') AND t.name = ? COLLATE NOCASE))"
                        .to_string(),
                );
                values.push(tag.to_string().into());
                values.push(tag.to_string().into());
            } else {
                clauses.push("1 = 0".to_string());
            }
        }
        _ => {
            if let Some(rid) = query.root_id.as_deref() {
                clauses.push("i.root_id = ?".to_string());
                values.push(rid.to_string().into());
                let folder = query.folder_rel_path.as_deref().unwrap_or("");
                if query.recursive {
                    if !folder.is_empty() {
                        clauses.push("(i.folder_rel_path = ? OR i.folder_rel_path LIKE ?)".to_string());
                        values.push(folder.to_string().into());
                        values.push(format!("{folder}/%").into());
                    }
                } else {
                    clauses.push("i.folder_rel_path = ?".to_string());
                    values.push(folder.to_string().into());
                }
            }
        }
    }
    if let Some(kind) = media_kind {
        clauses.push("i.media_kind = ?".to_string());
        values.push(kind.to_string().into());
    }
    if query.favorite_only && scope != "favorites" {
        clauses.push("i.favorite = 1".to_string());
    }
    if scope != "tag" {
        if query.untagged_only {
            clauses.push(
                "NOT EXISTS (SELECT 1 FROM archive_item_tags it WHERE it.item_id = i.id)"
                    .to_string(),
            );
        } else if let Some(tag) = tag_filter {
            clauses.push(
                "(EXISTS (SELECT 1 FROM archive_item_tags it JOIN archive_tags t ON t.id = it.tag_id WHERE it.item_id = i.id AND t.name = ? COLLATE NOCASE)
                  OR EXISTS (SELECT 1 FROM archive_folder_tags ft JOIN archive_tags t ON t.id = ft.tag_id JOIN archive_folders f ON f.id = ft.folder_id WHERE f.root_id = i.root_id AND (i.folder_rel_path = f.rel_path OR i.folder_rel_path LIKE f.rel_path || '/%') AND t.name = ? COLLATE NOCASE))"
                    .to_string(),
            );
            values.push(tag.to_string().into());
            values.push(tag.to_string().into());
        }
    }
    match query.condition.as_deref() {
        Some("resume") => {
            clauses.push("i.resume_ms > 0".to_string());
        }
        Some("large") => {
            clauses.push("i.byte_size >= 52428800".to_string());
        }
        Some("recent30") => {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as i64;
            let cutoff = now_ms.saturating_sub(30 * 86_400_000);
            clauses.push("i.mtime_ms >= ?".to_string());
            values.push(cutoff.into());
        }
        _ => {}
    }
    if let Some(ref needle) = search_needle {
        clauses.push(
            "(LOWER(i.file_name) LIKE ? OR LOWER(i.rel_path) LIKE ? OR EXISTS (SELECT 1 FROM archive_item_tags it JOIN archive_tags t ON t.id = it.tag_id WHERE it.item_id = i.id AND LOWER(t.name) LIKE ?))"
                .to_string(),
        );
        values.push(needle.clone().into());
        values.push(needle.clone().into());
        values.push(needle.clone().into());
    }

    let where_sql = clauses.join(" AND ");
    let count_sql = format!("SELECT COUNT(*) FROM archive_items i WHERE {where_sql}");
    let total_items: i64 = conn
        .query_row(&count_sql, rusqlite::params_from_iter(values.iter()), |row| row.get(0))
        .map_err(|e| e.to_string())?;

    let dir = match query.direction.as_deref() {
        Some("asc") => "ASC",
        Some("desc") => "DESC",
        _ => match query.sort.as_deref() {
            Some("name") => "ASC",
            _ => "DESC",
        },
    };
    let order_by = match query.sort.as_deref() {
        Some("mtime") => format!("i.mtime_ms {dir}, i.file_name COLLATE NOCASE ASC"),
        Some("size") => format!("i.byte_size {dir}, i.file_name COLLATE NOCASE ASC"),
        Some("duration") => format!("COALESCE(i.duration_ms, -1) {dir}, i.file_name COLLATE NOCASE ASC"),
        Some("recent") => format!("COALESCE(i.last_viewed_at, '') {dir}, i.mtime_ms DESC"),
        _ if scope == "recent" => "i.last_viewed_at DESC, i.file_name COLLATE NOCASE ASC".to_string(),
        _ => format!("i.file_name COLLATE NOCASE {dir}, i.rel_path COLLATE NOCASE ASC"),
    };

    let limit = query.limit.unwrap_or(500).clamp(1, 2000);
    let offset = query.offset.unwrap_or(0).max(0);
    let mut item_values = values;
    item_values.push(limit.into());
    item_values.push(offset.into());

    let items_sql = format!(
        "SELECT i.id, i.root_id, i.rel_path, i.folder_rel_path, i.file_name, i.media_kind,
                i.extension, i.byte_size, i.mtime_ms, i.width, i.height, i.duration_ms,
                i.favorite, i.last_viewed_at, i.resume_ms
         FROM archive_items i
         WHERE {where_sql}
         ORDER BY {order_by}
         LIMIT ? OFFSET ?"
    );
    let mut stmt = conn.prepare(&items_sql).map_err(|e| e.to_string())?;
    let mut items: Vec<ArchiveItem> = stmt
        .query_map(rusqlite::params_from_iter(item_values.iter()), |row| {
            Ok(ArchiveItem {
                id: row.get(0)?,
                root_id: row.get(1)?,
                rel_path: row.get(2)?,
                folder_rel_path: row.get(3)?,
                file_name: row.get(4)?,
                media_kind: row.get(5)?,
                extension: row.get(6)?,
                byte_size: row.get(7)?,
                mtime_ms: row.get(8)?,
                width: row.get(9)?,
                height: row.get(10)?,
                duration_ms: row.get(11)?,
                favorite: row.get::<_, i64>(12)? != 0,
                last_viewed_at: row.get(13)?,
                resume_ms: row.get(14)?,
                tags: Vec::new(),
            })
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    attach_item_tags(conn, &mut items)?;

    Ok(ArchiveListing {
        folders,
        items,
        total_items,
        root_accessible,
    })
}

fn query_child_folders(
    conn: &Connection,
    root_id: &str,
    parent_rel: &str,
    search_needle: Option<&str>,
) -> Result<Vec<ArchiveFolder>, String> {
    let sql = if search_needle.is_some() {
        "SELECT id, root_id, rel_path, parent_rel_path, name,
                direct_item_count, recursive_item_count, total_bytes, cover_item_id, favorite
         FROM archive_folders
         WHERE root_id = ?1 AND missing_since IS NULL
           AND (LOWER(name) LIKE ?2 OR LOWER(rel_path) LIKE ?2)
           AND (?3 = '' OR rel_path LIKE ?3 || '/%')
         ORDER BY name COLLATE NOCASE ASC"
    } else {
        "SELECT id, root_id, rel_path, parent_rel_path, name,
                direct_item_count, recursive_item_count, total_bytes, cover_item_id, favorite
         FROM archive_folders
         WHERE root_id = ?1 AND missing_since IS NULL
           AND COALESCE(parent_rel_path, '') = ?2
         ORDER BY name COLLATE NOCASE ASC"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = if let Some(needle) = search_needle {
        stmt.query_map(params![root_id, needle, parent_rel], map_folder_row)
    } else {
        stmt.query_map(params![root_id, parent_rel], map_folder_row)
    }
    .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn query_favorite_folders(
    conn: &Connection,
    search_needle: Option<&str>,
) -> Result<Vec<ArchiveFolder>, String> {
    let sql = if search_needle.is_some() {
        "SELECT id, root_id, rel_path, parent_rel_path, name,
                direct_item_count, recursive_item_count, total_bytes, cover_item_id, favorite
         FROM archive_folders
         WHERE favorite = 1 AND missing_since IS NULL
           AND (LOWER(name) LIKE ?1 OR LOWER(rel_path) LIKE ?1)
         ORDER BY name COLLATE NOCASE ASC"
    } else {
        "SELECT id, root_id, rel_path, parent_rel_path, name,
                direct_item_count, recursive_item_count, total_bytes, cover_item_id, favorite
         FROM archive_folders
         WHERE favorite = 1 AND missing_since IS NULL
         ORDER BY name COLLATE NOCASE ASC"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = if let Some(needle) = search_needle {
        stmt.query_map([needle], map_folder_row)
    } else {
        stmt.query_map([], map_folder_row)
    }
    .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn query_tagged_folders(
    conn: &Connection,
    tag: &str,
    search_needle: Option<&str>,
) -> Result<Vec<ArchiveFolder>, String> {
    let sql = if search_needle.is_some() {
        "SELECT f.id, f.root_id, f.rel_path, f.parent_rel_path, f.name,
                f.direct_item_count, f.recursive_item_count, f.total_bytes, f.cover_item_id, f.favorite
         FROM archive_folders f
         JOIN archive_folder_tags ft ON ft.folder_id = f.id
         JOIN archive_tags t ON t.id = ft.tag_id
         WHERE f.missing_since IS NULL AND t.name = ?1 COLLATE NOCASE
           AND (LOWER(f.name) LIKE ?2 OR LOWER(f.rel_path) LIKE ?2)
         ORDER BY f.name COLLATE NOCASE ASC"
    } else {
        "SELECT f.id, f.root_id, f.rel_path, f.parent_rel_path, f.name,
                f.direct_item_count, f.recursive_item_count, f.total_bytes, f.cover_item_id, f.favorite
         FROM archive_folders f
         JOIN archive_folder_tags ft ON ft.folder_id = f.id
         JOIN archive_tags t ON t.id = ft.tag_id
         WHERE f.missing_since IS NULL AND t.name = ?1 COLLATE NOCASE
         ORDER BY f.name COLLATE NOCASE ASC"
    };
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let rows = if let Some(needle) = search_needle {
        stmt.query_map(params![tag, needle], map_folder_row)
    } else {
        stmt.query_map([tag], map_folder_row)
    }
    .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn map_folder_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ArchiveFolder> {
    Ok(ArchiveFolder {
        id: row.get(0)?,
        root_id: row.get(1)?,
        rel_path: row.get(2)?,
        parent_rel_path: row.get(3)?,
        name: row.get(4)?,
        direct_item_count: row.get(5)?,
        recursive_item_count: row.get(6)?,
        total_bytes: row.get(7)?,
        cover_item_id: row.get(8)?,
        favorite: row.get::<_, i64>(9)? != 0,
        tags: Vec::new(),
    })
}

fn attach_folder_tags(conn: &Connection, folders: &mut [ArchiveFolder]) -> Result<(), String> {
    if folders.is_empty() {
        return Ok(());
    }
    let mut stmt = conn
        .prepare(
            "SELECT t.name FROM archive_folder_tags ft
             JOIN archive_tags t ON t.id = ft.tag_id
             WHERE ft.folder_id = ?1
             ORDER BY t.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    for folder in folders.iter_mut() {
        folder.tags = stmt
            .query_map([&folder.id], |row| row.get(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<String>, _>>()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn attach_item_tags(conn: &Connection, items: &mut [ArchiveItem]) -> Result<(), String> {
    if items.is_empty() {
        return Ok(());
    }
    let mut stmt = conn
        .prepare(
            "SELECT t.name FROM archive_item_tags it
             JOIN archive_tags t ON t.id = it.tag_id
             WHERE it.item_id = ?1
             ORDER BY t.name COLLATE NOCASE ASC",
        )
        .map_err(|e| e.to_string())?;
    for item in items.iter_mut() {
        item.tags = stmt
            .query_map([&item.id], |row| row.get(0))
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<String>, _>>()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ensure_item_fingerprint(conn: &Connection, item_id: &str) {
    let row: Option<(String, String, i64, String)> = conn
        .query_row(
            "SELECT r.root_path, i.rel_path, i.byte_size, i.quick_fingerprint
             FROM archive_items i
             JOIN archive_roots r ON r.id = i.root_id
             WHERE i.id = ?1",
            [item_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .ok()
        .flatten();
    let Some((root_path, rel_path, byte_size, existing_fp)) = row else {
        return;
    };
    if !existing_fp.is_empty() {
        return;
    }
    if let Ok(abs) = resolve_safe_path(Path::new(&root_path), &rel_path) {
        if let Ok(fp) = compute_quick_fingerprint(&abs, byte_size.max(0) as u64) {
            let _ = conn.execute(
                "UPDATE archive_items SET quick_fingerprint = ?1 WHERE id = ?2",
                params![fp, item_id],
            );
        }
    }
}

pub fn set_items_favorite(conn: &Connection, item_ids: &[String], favorite: bool) -> Result<(), String> {
    let val = if favorite { 1 } else { 0 };
    for id in item_ids {
        conn.execute(
            "UPDATE archive_items SET favorite = ?1 WHERE id = ?2",
            params![val, id],
        )
        .map_err(|e| e.to_string())?;
        if favorite {
            ensure_item_fingerprint(conn, id);
        }
    }
    Ok(())
}

pub fn set_folder_favorite(conn: &Connection, folder_id: &str, favorite: bool) -> Result<(), String> {
    let val = if favorite { 1 } else { 0 };
    conn.execute(
        "UPDATE archive_folders SET favorite = ?1 WHERE id = ?2",
        params![val, folder_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn update_item_playback(
    conn: &Connection,
    item_id: &str,
    resume_ms: Option<i64>,
    mark_viewed: bool,
) -> Result<(), String> {
    let now = now_iso();
    match (resume_ms, mark_viewed) {
        (Some(ms), true) => {
            conn.execute(
                "UPDATE archive_items SET resume_ms = ?1, last_viewed_at = ?2 WHERE id = ?3",
                params![ms.max(0), now, item_id],
            )
            .map_err(|e| e.to_string())?;
        }
        (Some(ms), false) => {
            conn.execute(
                "UPDATE archive_items SET resume_ms = ?1 WHERE id = ?2",
                params![ms.max(0), item_id],
            )
            .map_err(|e| e.to_string())?;
        }
        (None, true) => {
            conn.execute(
                "UPDATE archive_items SET last_viewed_at = ?1 WHERE id = ?2",
                params![now, item_id],
            )
            .map_err(|e| e.to_string())?;
        }
        (None, false) => {}
    }
    ensure_item_fingerprint(conn, item_id);
    Ok(())
}

fn ensure_tag_id(conn: &Connection, raw: &str) -> Result<Option<i64>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    conn.execute(
        "INSERT OR IGNORE INTO archive_tags (name) VALUES (?1)",
        [trimmed],
    )
    .map_err(|e| e.to_string())?;
    let id: i64 = conn
        .query_row(
            "SELECT id FROM archive_tags WHERE name = ?1 COLLATE NOCASE",
            [trimmed],
            |row| row.get(0),
        )
        .map_err(|e| e.to_string())?;
    Ok(Some(id))
}

pub fn set_items_tags(
    conn: &Connection,
    item_ids: &[String],
    add_tags: &[String],
    remove_tags: &[String],
) -> Result<(), String> {
    for tag in add_tags {
        if let Some(tag_id) = ensure_tag_id(conn, tag)? {
            for item_id in item_ids {
                conn.execute(
                    "INSERT OR IGNORE INTO archive_item_tags (item_id, tag_id) VALUES (?1, ?2)",
                    params![item_id, tag_id],
                )
                .map_err(|e| e.to_string())?;
                ensure_item_fingerprint(conn, item_id);
            }
        }
    }
    for tag in remove_tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tag_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM archive_tags WHERE name = ?1 COLLATE NOCASE",
                [trimmed],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(tag_id) = tag_id {
            for item_id in item_ids {
                conn.execute(
                    "DELETE FROM archive_item_tags WHERE item_id = ?1 AND tag_id = ?2",
                    params![item_id, tag_id],
                )
                .map_err(|e| e.to_string())?;
            }
        }
    }
    cleanup_unused_tags(conn)?;
    Ok(())
}

pub fn set_folder_tags(
    conn: &Connection,
    folder_id: &str,
    add_tags: &[String],
    remove_tags: &[String],
) -> Result<(), String> {
    for tag in add_tags {
        if let Some(tag_id) = ensure_tag_id(conn, tag)? {
            conn.execute(
                "INSERT OR IGNORE INTO archive_folder_tags (folder_id, tag_id) VALUES (?1, ?2)",
                params![folder_id, tag_id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    for tag in remove_tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tag_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM archive_tags WHERE name = ?1 COLLATE NOCASE",
                [trimmed],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(tag_id) = tag_id {
            conn.execute(
                "DELETE FROM archive_folder_tags WHERE folder_id = ?1 AND tag_id = ?2",
                params![folder_id, tag_id],
            )
            .map_err(|e| e.to_string())?;
        }
    }
    cleanup_unused_tags(conn)?;
    Ok(())
}

pub fn cleanup_unused_tags(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "DELETE FROM archive_tags
         WHERE id NOT IN (SELECT tag_id FROM archive_item_tags)
           AND id NOT IN (SELECT tag_id FROM archive_folder_tags)",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn update_item_probe(
    conn: &Connection,
    item_id: &str,
    width: Option<i64>,
    height: Option<i64>,
    duration_ms: Option<i64>,
) -> Result<(), String> {
    conn.execute(
        "UPDATE archive_items
         SET width = COALESCE(?1, width),
             height = COALESCE(?2, height),
             duration_ms = COALESCE(?3, duration_ms)
         WHERE id = ?4",
        params![width, height, duration_ms, item_id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
