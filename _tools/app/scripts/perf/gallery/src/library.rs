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
    pub area: i32,
    pub group_id: String,
    pub search: String,
    pub tags: Vec<(String, bool)>,
    pub favorite: bool,
    pub folder_id: String,
    pub direct_only: bool,
    pub media_filter: i32,
    pub aspect: i32,
    pub sort_mode: i32,
    pub shuffle_seed: u64,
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
    pub filename: String,
    pub byte_size: u64,
    pub creator: String,
    pub handle: String,
    pub published: String,
    pub collected: String,
    pub import_source: String,
    pub current_year: String,
    pub weekday: String,
    original: PathBuf,
    pub(super) thumbnail: PathBuf,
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

fn local_root(root: &Path) -> Result<PathBuf, String> {
    if !local(root) {
        return Err(CATALOG_ERROR.into());
    }
    let root = root.canonicalize().map_err(|_| CATALOG_ERROR)?;
    if !local(&root) {
        return Err(CATALOG_ERROR.into());
    }
    Ok(root)
}

const EXTENSION_SQL: &str = "CASE WHEN asset.relative_path GLOB '*.jpg' THEN 'jpg'
                     WHEN asset.relative_path GLOB '*.jpeg' THEN 'jpeg'
                     WHEN asset.relative_path GLOB '*.png' THEN 'png'
                     WHEN asset.relative_path GLOB '*.webp' THEN 'webp' END";

fn eligibility() -> String {
    format!("asset.status='normal' AND asset.media_kind='image'
           AND asset.import_source IS NOT 'favorite_cover'
           AND typeof(asset.width)='integer' AND asset.width BETWEEN 1 AND 4294967295
           AND typeof(asset.height)='integer' AND asset.height BETWEEN 1 AND 4294967295
           AND length(asset.content_hash)=64 AND instr(asset.content_hash, char(0))=0
           AND asset.content_hash NOT GLOB '*[^0-9a-fA-F]*'
           AND asset.relative_path='assets/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.'||({EXTENSION_SQL})
           AND asset.thumbnail_relative_path='thumbnails/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.webp'
           AND date(asset.collected_at, 'localtime') IS NOT NULL
           AND ({CONTENT_RATING_SQL})='g'")
}

// Use the same local calendar day and eligibility as the paged gallery.
pub fn saved_days(
    root: &Path,
) -> Result<std::collections::BTreeMap<chrono::NaiveDate, i32>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = eligibility();
    let sql = format!(
        "SELECT date(asset.collected_at,'localtime') AS saved, count(*)
       FROM assets asset WHERE {eligible} GROUP BY saved"
    );
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i32>(1)?))
        })
        .map_err(|_| CATALOG_ERROR)?;
    rows.map(|row| {
        let (date, count) = row.map_err(|_| CATALOG_ERROR)?;
        Ok((date.parse().map_err(|_| CATALOG_ERROR)?, count))
    })
    .collect()
}

mod post;
pub mod releases;
pub mod works;
pub use post::siblings;
mod tags;
pub use tags::{tags, vocabulary, Tag};
mod facts;
pub use facts::{facts, Facts};
mod indices;
pub use indices::groups;

pub struct Group {
    pub subtitle: String,
    pub first_saved: String,
    pub last_saved: String,
    pub covers: Vec<Item>,
    pub id: String,
    pub name: String,
    pub depth: i32,
    pub count: i32,
}

// A folder appears only if it or a descendant contains a displayable image.
// UNION deduplicates membership at each ancestor for cross-linked images.
pub fn folders(root: &Path) -> Result<Vec<Group>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = eligibility();
    let sql = format!(
        "WITH RECURSIVE eligible(id) AS MATERIALIZED (
            SELECT asset.id FROM assets AS asset WHERE {eligible}
              AND EXISTS(SELECT 1 FROM asset_classifications WHERE asset_id=asset.id)
        ), memberships(folder_id,asset_id) AS (
            SELECT link.classification_id,link.asset_id FROM asset_classifications AS link
            JOIN eligible ON eligible.id=link.asset_id
            UNION
            SELECT entry.parent_id,m.asset_id FROM memberships AS m
            JOIN classification_entries AS entry ON entry.id=m.folder_id
            WHERE entry.parent_id IS NOT NULL
        ), totals(folder_id,n) AS (
            SELECT folder_id,count(*) FROM memberships GROUP BY folder_id
        )
        SELECT entry.id,entry.name,entry.parent_id,totals.n
        FROM classification_entries AS entry JOIN totals ON totals.folder_id=entry.id
        ORDER BY entry.parent_id,entry.name COLLATE NOCASE,entry.id"
    );
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([], |row| {
            let parent: Option<String> = row.get(2)?;
            Ok((
                parent.unwrap_or_default(),
                Group {
                    subtitle: String::new(),
                    first_saved: String::new(),
                    last_saved: String::new(),
                    covers: Vec::new(),
                    id: row.get(0)?,
                    name: row.get(1)?,
                    depth: 0,
                    count: row.get(3)?,
                },
            ))
        })
        .map_err(|_| CATALOG_ERROR)?;
    let mut children = std::collections::HashMap::<String, Vec<Group>>::new();
    for row in rows {
        let (parent, entry) = row.map_err(|_| CATALOG_ERROR)?;
        children.entry(parent).or_default().push(entry);
    }
    Ok(flatten(children))
}

fn flatten(mut children: std::collections::HashMap<String, Vec<Group>>) -> Vec<Group> {
    let mut stack = children.remove("").unwrap_or_default();
    stack.reverse();
    let mut result = Vec::new();
    while let Some(entry) = stack.pop() {
        if let Some(nested) = children.remove(&entry.id) {
            for mut child in nested.into_iter().rev() {
                child.depth = entry.depth + 1;
                stack.push(child);
            }
        }
        result.push(entry);
    }
    result
}

fn item_columns() -> String {
    format!(
        "date(asset.collected_at, 'localtime'), asset.width, asset.height,
                coalesce(nullif(asset.title,''), asset.original_name), asset.id,
                asset.content_hash,
                {EXTENSION_SQL} AS pilot_ext,
                EXISTS(SELECT 1 FROM asset_likes WHERE asset_id=asset.id) AS pilot_favorite,
                asset.original_name, asset.byte_size, coalesce(asset.creator_name, ''),
                coalesce(asset.creator_handle, ''),
                CASE WHEN length(asset.source_published_at) <= 10 THEN asset.source_published_at
                     ELSE strftime('%Y-%m-%d %H:%M', asset.source_published_at, 'localtime') END,
                strftime('%Y-%m-%d %H:%M', asset.collected_at, 'localtime'),
                coalesce(asset.import_source, ''), strftime('%Y', 'now', 'localtime'),
                CASE WHEN date(asset.collected_at,'localtime')=date('now','localtime') THEN '오늘'
                     ELSE strftime('%w',asset.collected_at,'localtime') END"
    )
}

fn read_item(root: &Path, row: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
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
        filename: row.get(8)?,
        byte_size: row.get::<_, i64>(9)?.max(0) as u64,
        creator: row.get(10)?,
        handle: row.get(11)?,
        published: row.get::<_, Option<String>>(12)?.unwrap_or_default(),
        collected: row.get(13)?,
        import_source: row.get(14)?,
        current_year: row.get(15)?,
        weekday: row.get(16)?,
        original: root
            .join("assets")
            .join(prefix)
            .join(format!("{hash}.{ext}")),
        thumbnail: root
            .join("thumbnails")
            .join(prefix)
            .join(format!("{hash}.webp")),
    })
}

fn query(root: &Path, q: &Query, id: Option<&str>) -> Result<Vec<Item>, String> {
    let root = local_root(root)?;
    let eligible = eligibility();
    let (conn, _guards) = open(&root)?;
    let columns = item_columns();
    let area_scope = indices::scope(q)?;
    let mut tag_scope = String::new();
    for (index, (_, excluded)) in q.tags.iter().enumerate() {
        tag_scope.push_str(if *excluded { " AND NOT (" } else { " AND (" });
        tag_scope.push_str(&tags::filter(index));
        tag_scope.push(')');
    }
    let scope = if id.is_some() {
        "asset.id=?1"
    } else {
        "?1 IS NULL"
    };
    // Match the PC's hash pivot for random order. The session keeps the same
    // pivot across pages and uses the ID as a deterministic final tie breaker.
    let order = match q.sort_mode {
        1 => "asset.collected_at ASC, asset.id ASC".to_owned(),
        2 => "pilot_favorite DESC, asset.collected_at DESC, asset.id DESC".to_owned(),
        3 => format!("CASE WHEN asset.content_hash >= '{:016x}' THEN 0 ELSE 1 END, asset.content_hash, asset.id", q.shuffle_seed),
        _ => "asset.collected_at DESC, asset.id DESC".to_owned(),
    };
    let offset = q.page.checked_mul(PAGE_SIZE).ok_or(CATALOG_ERROR)?;
    // Apply the complete content-addressed path contract before LIMIT/OFFSET.
    // A rejected row must neither consume a page slot nor advertise another page.
    let sql = format!(
        "SELECT {columns}
         FROM assets AS asset
         WHERE {scope} AND ({area_scope}) {tag_scope}
           AND (?2='' OR instr(lower(asset.title), lower(?2))
                      OR instr(lower(asset.original_name), lower(?2))
                      OR instr(lower(asset.creator_name), lower(?2))
                      OR instr(lower(asset.creator_handle), lower(?2)))
           AND (?3=0 OR pilot_favorite)
           AND ?6 IN (0,1)
           AND (?7=0
                OR (?7=1 AND asset.width*5 >= asset.height*4 AND asset.width*4 <= asset.height*5)
                OR (?7=2 AND asset.width*4 > asset.height*5)
                OR (?7=3 AND asset.width*5 < asset.height*4))
           AND {eligible}
           AND (?8='' OR asset.id IN (
             WITH RECURSIVE scope(id) AS (
               SELECT ?8 UNION SELECT e.id FROM classification_entries AS e
               JOIN scope ON e.parent_id=scope.id WHERE NOT ?9
             ) SELECT asset_id FROM asset_classifications WHERE classification_id IN scope
           ))
         ORDER BY {order} LIMIT ?4 OFFSET ?5"
    );
    let mut statement = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let args = params![
        id,
        q.search.trim(),
        q.favorite,
        PAGE_SIZE as i64 + 1,
        i64::try_from(offset).map_err(|_| CATALOG_ERROR)?,
        q.media_filter,
        q.aspect,
        &q.folder_id,
        q.direct_only,
        &q.group_id,
    ];
    let mut bound = args.to_vec();
    if !q.tags.is_empty() {
        bound.push(&tags::DICTIONARY);
        for (key, _) in &q.tags {
            bound.push(key);
        }
    }
    let rows = statement
        .query_map(bound.as_slice(), |row| read_item(&root, row))
        .map_err(|_| CATALOG_ERROR)?;
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| CATALOG_ERROR.into())
}
