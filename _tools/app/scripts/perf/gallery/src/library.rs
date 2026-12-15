//! Read-only local catalog for the standalone PC pilot.
use rusqlite::{params, Connection, OpenFlags};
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

pub const PAGE_SIZE: usize = 168;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Query {
    pub search: String,
    pub favorite: bool,
    pub oldest: bool,
    pub page: usize,
}

pub struct Page {
    pub items: Vec<Item>,
    pub more: bool,
}

#[derive(Clone)]
pub struct Item {
    pub day: String,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub id: String,
    pub favorite: bool,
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
pub(super) fn local(path: &Path) -> bool {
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
pub(super) fn local(path: &Path) -> bool {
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

pub fn page(root: &Path, q: &Query) -> Result<Page, String> {
    let mut items = query(root, q, None)?;
    let more = items.len() > PAGE_SIZE;
    items.truncate(PAGE_SIZE);
    Ok(Page { items, more })
}

/// Reapply eligibility by stable ID, even after the most recent page changes.
pub fn refresh(root: &Path, id: &str) -> Result<Option<Item>, String> {
    Ok(query(root, &Query::default(), Some(id))?.pop())
}

fn query(root: &Path, q: &Query, id: Option<&str>) -> Result<Vec<Item>, String> {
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
    let direction = if q.oldest { "ASC" } else { "DESC" };
    let offset = q.page.checked_mul(PAGE_SIZE).ok_or(CATALOG_ERROR)?;
    // Apply the complete content-addressed path contract before LIMIT/OFFSET.
    // A rejected row must neither consume a page slot nor advertise another page.
    let sql = format!(
        "SELECT date(asset.collected_at, 'localtime'), asset.width, asset.height,
                coalesce(nullif(asset.title,''), asset.original_name), asset.id,
                asset.content_hash,
                CASE WHEN asset.relative_path GLOB '*.jpg' THEN 'jpg'
                     WHEN asset.relative_path GLOB '*.jpeg' THEN 'jpeg'
                     WHEN asset.relative_path GLOB '*.png' THEN 'png'
                     WHEN asset.relative_path GLOB '*.webp' THEN 'webp' END AS pilot_ext,
                EXISTS(SELECT 1 FROM asset_likes WHERE asset_id=asset.id) AS pilot_favorite
         FROM assets AS asset
         WHERE {scope} AND asset.status='normal' AND asset.media_kind='image'
           AND (?2='' OR instr(lower(asset.title), lower(?2))
                      OR instr(lower(asset.original_name), lower(?2))
                      OR instr(lower(asset.creator_name), lower(?2))
                      OR instr(lower(asset.creator_handle), lower(?2)))
           AND (?3=0 OR pilot_favorite)
           AND asset.import_source IS NOT 'favorite_cover'
           AND typeof(asset.width)='integer' AND asset.width BETWEEN 1 AND 4294967295
           AND typeof(asset.height)='integer' AND asset.height BETWEEN 1 AND 4294967295
           AND length(asset.content_hash)=64 AND instr(asset.content_hash, char(0))=0
           AND asset.content_hash NOT GLOB '*[^0-9a-fA-F]*'
           AND asset.relative_path='assets/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.'||pilot_ext
           AND asset.thumbnail_relative_path='thumbnails/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.webp'
           AND date(asset.collected_at, 'localtime') IS NOT NULL
           AND ({CONTENT_RATING_SQL})='g'
         ORDER BY asset.collected_at {direction}, asset.id {direction} LIMIT ?4 OFFSET ?5"
    );
    let mut statement = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let args = params![
        id,
        q.search.trim(),
        q.favorite,
        PAGE_SIZE as i64 + 1,
        i64::try_from(offset).map_err(|_| CATALOG_ERROR)?
    ];
    let rows = statement
        .query_map(args, |row| {
            // Reconstruct both paths from allowlisted components, never a raw path.
            let hash: String = row.get(5)?;
            let ext: String = row.get(6)?;
            if hash.len() != 64
                || !hash.bytes().all(|c| c.is_ascii_hexdigit())
                || !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp")
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let prefix = &hash[..2];
            Ok(Item {
                day: row.get(0)?,
                width: row.get(1)?,
                height: row.get(2)?,
                title: row.get(3)?,
                id: row.get(4)?,
                favorite: row.get(7)?,
                original: root
                    .join("assets")
                    .join(prefix)
                    .join(format!("{hash}.{ext}")),
                thumbnail: root
                    .join("thumbnails")
                    .join(prefix)
                    .join(format!("{hash}.webp")),
            })
        })
        .map_err(|_| CATALOG_ERROR)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| CATALOG_ERROR.into())
}
