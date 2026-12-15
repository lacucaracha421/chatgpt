//! Read-only local catalog for the standalone PC pilot.
use rusqlite::{Connection, OpenFlags};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

// Keep identical to src-tauri/src/library/auto_tags.rs. A display override
// cannot grant access, and an unknown or more restrictive tie blocks access.
const CONTENT_RATING_SQL: &str = "CASE WHEN asset.media_kind='video' THEN NULL ELSE
    (SELECT CASE tagged.tag WHEN 'rating:g' THEN 'g' WHEN 'rating:s' THEN 's'
        WHEN 'rating:q' THEN 'q' WHEN 'rating:e' THEN 'e' ELSE NULL END
     FROM asset_auto_tags AS tagged
     JOIN auto_tag_vocabulary AS vocabulary ON vocabulary.tag=tagged.tag
     WHERE tagged.asset_id=asset.id AND vocabulary.category='rating'
     ORDER BY tagged.score DESC, CASE tagged.tag WHEN 'rating:e' THEN 3
        WHEN 'rating:q' THEN 2 WHEN 'rating:s' THEN 1 WHEN 'rating:g' THEN 0 ELSE 4 END DESC
     LIMIT 1) END";

const CATALOG_ERROR: &str = "Unable to read the local catalog safely.";
const WAL_ERROR: &str = "Open Lakomics with this library before reading the live catalog.";

#[derive(Clone)]
pub struct Item {
    pub day: String,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub id: String,
    original: PathBuf,
    thumbnail: PathBuf,
}

// All callers use absolute paths assembled under the canonical root. Reject
// redirects even within the library, including to a different asset's bytes.
fn checked_file(path: &Path) -> io::Result<File> {
    if fs::canonicalize(path)? != path {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut options = File::options();
    options.read(true);
    // Keep the validated name in place while reading, including during
    // SQLite's separate open of the WAL. Allow concurrent readers and writers.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(0x01 | 0x02); // FILE_SHARE_READ | FILE_SHARE_WRITE
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() || fs::canonicalize(path)? != path {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

impl Item {
    pub fn bytes(&self, original: bool) -> io::Result<Vec<u8>> {
        let read = || {
            let thumbnail = checked_file(&self.thumbnail)?;
            let mut file = if original {
                checked_file(&self.original)?
            } else {
                thumbnail
            };
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            Ok(bytes)
        };
        read().map_err(|e: io::Error| e.kind().into())
    }
}

#[cfg(windows)]
fn local(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let drive = [letter as u16, b':' as u16, b'\\' as u16, 0];
    // SAFETY: drive is a live, NUL-terminated UTF-16 drive root.
    // Accept removable, fixed and RAM disks, excluding mapped network drives.
    path.is_absolute() && matches!(unsafe { GetDriveTypeW(drive.as_ptr()) }, 2 | 3 | 6)
}

#[cfg(not(windows))]
fn local(path: &Path) -> bool {
    path.is_absolute()
}

fn open(root: &Path) -> Result<(Connection, Vec<File>), &'static str> {
    let db = root.join("library.sqlite");
    let mut header = [0u8; 20];
    let mut file = checked_file(&db).map_err(|_| CATALOG_ERROR)?;
    file.read_exact(&mut header).map_err(|_| CATALOG_ERROR)?;
    let mut guards = vec![file];
    if !matches!(root.join("library.sqlite-journal").symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err(CATALOG_ERROR);
    }
    // A read-only SQLite connection can still create missing WAL sidecars.
    // Require the live pair and never use immutable mode (it ignores WAL data).
    if header[18] == 2 || header[19] == 2 {
        for name in ["library.sqlite-wal", "library.sqlite-shm"] {
            guards.push(checked_file(&root.join(name)).map_err(|_| WAL_ERROR)?);
        }
    }
    let path = db.to_str().ok_or(CATALOG_ERROR)?;
    #[cfg(windows)]
    let path = format!("/{}", path.trim_start_matches(r"\\?\").replace('\\', "/"));
    let escaped = path
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23");
    let conn = Connection::open_with_flags(
        format!("file://{escaped}?mode=ro&readonly_shm=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(|_| CATALOG_ERROR)?;
    conn.execute_batch(
        "PRAGMA query_only=ON; PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;",
    )
    .map_err(|_| CATALOG_ERROR)?;
    Ok((conn, guards))
}

pub fn read(root: &Path) -> Result<Vec<Item>, String> {
    query(root, None)
}

/// Reapply eligibility by stable ID, even after the most recent page changes.
pub fn refresh(root: &Path, id: &str) -> Result<Option<Item>, String> {
    Ok(query(root, Some(id))?.pop())
}

fn query(root: &Path, id: Option<&str>) -> Result<Vec<Item>, String> {
    if !local(root) {
        return Err(CATALOG_ERROR.into());
    }
    let root = root.canonicalize().map_err(|_| CATALOG_ERROR)?;
    if !local(&root) {
        return Err(CATALOG_ERROR.into());
    }
    let (conn, _guards) = open(&root)?;
    let scope = if id.is_some() {
        "asset.id=?1"
    } else {
        "?1 IS NULL"
    };
    let sql = format!(
        "SELECT date(asset.collected_at, 'localtime'), asset.width, asset.height,
                coalesce(nullif(asset.title,''), asset.original_name), asset.id,
                asset.content_hash, asset.relative_path, asset.thumbnail_relative_path
         FROM assets AS asset
         WHERE {scope} AND asset.status='normal' AND asset.media_kind='image'
           AND asset.width > 0 AND asset.height > 0
           AND asset.import_source IS NOT 'favorite_cover'
           AND asset.thumbnail_relative_path LIKE 'thumbnails/%.webp'
           AND (asset.relative_path LIKE 'assets/%.jpg' OR asset.relative_path LIKE 'assets/%.jpeg'
             OR asset.relative_path LIKE 'assets/%.png' OR asset.relative_path LIKE 'assets/%.webp')
           AND date(asset.collected_at, 'localtime') IS NOT NULL
           AND ({CONTENT_RATING_SQL})='g'
         ORDER BY asset.collected_at DESC, asset.id DESC LIMIT 1008"
    );
    let mut statement = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = statement
        .query_map([id], |row| {
            // Only accept the content-addressed layout from library/ingestion.rs.
            // Never join a path supplied by a catalog row directly to the root.
            let hash: String = row.get(5)?;
            let path: String = row.get(6)?;
            let thumb: String = row.get(7)?;
            if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Ok(None);
            }
            let prefix = &hash[..2];
            let Some((stem, ext)) = path.rsplit_once('.') else {
                return Ok(None);
            };
            if !matches!(ext, "jpg" | "jpeg" | "png" | "webp")
                || stem != format!("assets/{prefix}/{hash}")
                || thumb != format!("thumbnails/{prefix}/{hash}.webp")
            {
                return Ok(None);
            }
            Ok(Some(Item {
                day: row.get(0)?,
                width: row.get(1)?,
                height: row.get(2)?,
                title: row.get(3)?,
                id: row.get(4)?,
                original: root
                    .join("assets")
                    .join(prefix)
                    .join(format!("{hash}.{ext}")),
                thumbnail: root
                    .join("thumbnails")
                    .join(prefix)
                    .join(format!("{hash}.webp")),
            }))
        })
        .map_err(|_| CATALOG_ERROR)?;
    let mut items = Vec::new();
    for row in rows {
        if let Some(item) = row.map_err(|_| CATALOG_ERROR)? {
            items.push(item);
        }
    }
    Ok(items)
}
