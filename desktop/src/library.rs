//! Read-only local catalog for the standalone PC pilot.
use rusqlite::{params, Connection, OpenFlags};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const CATALOG_ERROR: &str = "Unable to read the local catalog safely.";
pub(crate) const BUSY_ERROR: &str = "The catalog is temporarily busy.";
pub(crate) const WAL_ERROR: &str =
    "Open Lakomics with this library before reading the live catalog.";

pub const PAGE_SIZE: usize = 168;

pub(crate) fn name_order(left: &[u16], right: &[u16]) -> std::cmp::Ordering {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CompareStringEx(
            locale: *const u16,
            flags: u32,
            left: *const u16,
            len: i32,
            right: *const u16,
            size: i32,
            version: *const (),
            reserved: *const (),
            sort: isize,
        ) -> i32;
    }
    if left.is_empty() || right.is_empty() {
        return left.cmp(right);
    }
    // ko-KR
    const KO: [u16; 6] = [107, 111, 45, 75, 82, 0];
    // NORM_IGNORECASE | NORM_IGNORENONSPACE | SORT_DIGITSASNUMBERS
    // SAFETY: the locale is terminated, input lengths are UTF-16 code units
    // and no buffer is mutated or retained across this synchronous call.
    match unsafe {
        CompareStringEx(
            KO.as_ptr(),
            0x0b,
            left.as_ptr(),
            left.len() as i32,
            right.as_ptr(),
            right.len() as i32,
            std::ptr::null(),
            std::ptr::null(),
            0,
        )
    } {
        1 => std::cmp::Ordering::Less,
        2 => std::cmp::Ordering::Equal,
        3 => std::cmp::Ordering::Greater,
        _ => left.cmp(right),
    }
}

#[derive(Clone, Default, Debug)]
pub struct Query {
    pub area: i32,
    pub group_id: String,
    pub search: String,
    pub tags: Vec<(String, bool)>,
    pub favorite: bool,
    pub folder_id: String,
    pub series_filter: String,
    pub series_snapshot: SeriesSnapshot,
    pub rated: Option<Vec<String>>,
    pub together: String,
    pub direct_only: bool,
    pub media_filter: i32,
    pub duration_filter: i32,
    pub safe_only: bool,
    pub aspect: i32,
    pub sort_mode: i32,
    pub shuffle_seed: u64,
    pub after: Option<String>,
}

impl Query {
    // Same inclusive lower and exclusive upper bounds as assetDurationFilter.ts.
    pub fn duration_range(&self) -> Option<std::ops::Range<u64>> {
        if self.media_filter == 1 {
            return None;
        }
        match self.duration_filter {
            1 => Some(0..30_000),
            2 => Some(30_000..60_000),
            3 => Some(60_000..300_000),
            4 => Some(300_000..u64::MAX),
            _ => None,
        }
    }
}

pub struct Page {
    pub items: Vec<Item>,
    pub more: bool,
    // The unfiltered gallery reuses the sidebar's full-library count.
    pub matching: Option<i32>,
}

#[derive(Clone)]
pub struct Item {
    pub class_mark: String,
    pub day: String,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub source: String,
    pub id: String,
    pub favorite: bool,
    pub filename: String,
    pub byte_size: u64,
    pub duration_ms: Option<u64>,
    // 0 is ready or an image. Other states have no usable poster yet.
    pub preparation: i32,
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
pub(super) fn checked_file(path: &Path) -> io::Result<File> {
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
    // Match the desktop video derivative layout. Only use the checked poster
    // directory of a ready catalog item, never a path supplied by the UI.
    pub fn scrub_frame(&self, ratio: f32) -> Option<PathBuf> {
        if self.preparation != 0 || !(0.0..=1.0).contains(&ratio) {
            return None;
        }
        let frames = self.duration_ms?.div_ceil(1000).clamp(1, 240);
        let index = (ratio * (frames - 1) as f32).round() as u32;
        Some(
            self.thumbnail
                .parent()?
                .join("scrub")
                .join(format!("{index:03}.webp")),
        )
    }

    pub fn video_file(&self) -> Option<(PathBuf, File)> {
        self.duration_ms?;
        let file = picks::video_file(&self.original)?;
        Some((self.original.clone(), file))
    }

    pub(crate) fn is_gif(&self) -> bool {
        self.original.extension().is_some_and(|e| e == "gif")
    }

    pub fn bytes(&self, original: bool) -> io::Result<Vec<u8>> {
        if original && self.duration_ms.is_some() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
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
    open_database(&root.join("library.sqlite"))
}

pub(crate) fn open_database(db: &Path) -> Result<(Connection, Vec<File>), &'static str> {
    guarded_reader(db, true)
}

// SQLite shares the first WAL mapping across the process. The editor must
// allow WAL locks for its writers, while its own database handle stays read-only.
fn guarded_reader(db: &Path, readonly_shm: bool) -> Result<(Connection, Vec<File>), &'static str> {
    let ext = db
        .extension()
        .and_then(|v| v.to_str())
        .ok_or(CATALOG_ERROR)?;
    let mut header = [0u8; 20];
    let mut file = checked_file(db).map_err(|_| CATALOG_ERROR)?;
    file.read_exact(&mut header).map_err(|_| CATALOG_ERROR)?;
    let mut guards = vec![file];
    if !matches!(db.with_extension(format!("{ext}-journal")).symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err(CATALOG_ERROR);
    }
    // A read-only SQLite connection can still create missing WAL sidecars.
    // Require the live pair and never use immutable mode (it ignores WAL data).
    if header[18] == 2 || header[19] == 2 {
        for name in ["wal", "shm"] {
            guards.push(
                checked_file(&db.with_extension(format!("{ext}-{name}"))).map_err(|_| WAL_ERROR)?,
            );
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
        format!("file://{escaped}?mode=ro&readonly_shm={}", u8::from(readonly_shm)),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(|_| CATALOG_ERROR)?;
    conn.execute_batch(
        "PRAGMA query_only=ON; PRAGMA temp_store=MEMORY; PRAGMA trusted_schema=OFF;",
    )
    .map_err(|_| CATALOG_ERROR)?;
    // These readers live for one listing and start with nothing cached. Mapping
    // the file reads pages Windows already holds without copying each one.
    // SQLite may decline the hint. Add nothing here that reads the schema:
    // it would wait out a writer before the caller can set a shorter limit.
    let _ = conn.pragma_update_and_check(None, "mmap_size", 1_i64 << 30, |r| r.get::<_, i64>(0));
    Ok((conn, guards))
}

pub fn page(root: &Path, q: &Query) -> Result<Page, String> {
    query(root, q, None, PAGE_SIZE, None)
}

pub fn reload(
    root: &Path,
    q: &Query,
    loaded: usize,
    series_total: Option<i32>,
) -> Result<Page, String> {
    query(root, q, None, loaded.max(PAGE_SIZE), series_total)
}

pub fn folder_cover(root: &Path, folder_id: String, safe_only: bool) -> Option<Item> {
    let q = Query {
        folder_id,
        safe_only,
        ..Default::default()
    };
    query(root, &q, None, 1, None).ok()?.items.pop()
}

/// The first pictures a character's gallery shows.
pub(crate) fn character_images(root: &Path, series: &str, target: &str, limit: usize) -> Vec<Item> {
    if series.is_empty() {
        return Vec::new();
    }
    let q = Query {
        folder_id: series.into(),
        series_filter: format!("target:{target}"),
        media_filter: 1,
        ..Default::default()
    };
    query(root, &q, None, limit, None).map_or_else(|_| Vec::new(), |page| page.items)
}

/// Use one guarded catalog read for the review grid. Release the reader
/// before starting any thumbnail I/O.
pub fn review_images(
    root: &Path,
    ids: &[&str],
) -> Result<std::collections::HashMap<String, Item>, String> {
    image_rows(root, ids, &eligibility())
}

// Private cover imports are only available by explicit ID in Favorites.
pub(crate) fn favorite_images(
    root: &Path,
    ids: &[&str],
) -> Result<std::collections::HashMap<String, Item>, String> {
    image_rows(root, ids, &valid_media(false, false, false))
}

fn image_rows(
    root: &Path,
    ids: &[&str],
    allowed: &str,
) -> Result<std::collections::HashMap<String, Item>, String> {
    let root = local_root(root)?;
    let (db, _guards) = open(&root)?;
    let ids = serde_json::to_string(ids).map_err(|_| CATALOG_ERROR)?;
    let sql = format!(
        "SELECT {} FROM assets asset WHERE asset.id IN (SELECT value FROM json_each(?1)) AND {allowed}",
        item_columns()
    );
    let mut statement = db.prepare(&sql).map_err(listing_error)?;
    let rows = statement
        .query_map([ids], |row| read_item(&root, row))
        .map_err(listing_error)?;
    Ok(rows
        .filter_map(Result::ok)
        .map(|item| (item.id.clone(), item))
        .collect())
}

/// Review and card previews take images only, even after the gallery changes.
pub fn refresh(root: &Path, id: &str) -> Result<Option<Item>, String> {
    Ok(query(
        root,
        &Query {
            media_filter: 1,
            ..Default::default()
        },
        Some(id),
        1,
        None,
    )?
    .items
    .pop())
}

pub fn refresh_gallery(root: &Path, id: &str, safe_only: bool) -> Result<Option<Item>, String> {
    Ok(query(
        root,
        &Query {
            safe_only,
            ..Default::default()
        },
        Some(id),
        1,
        None,
    )?
    .items
    .pop())
}

pub(super) fn local_root(root: &Path) -> Result<PathBuf, String> {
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
                     WHEN asset.relative_path GLOB '*.webp' THEN 'webp'
                     WHEN asset.relative_path GLOB '*.gif' THEN 'gif'
                     WHEN asset.relative_path GLOB '*.mp4' THEN 'mp4'
                     WHEN asset.relative_path GLOB '*.webm' THEN 'webm'
                     WHEN asset.relative_path GLOB '*.mov' THEN 'mov' END";

// Home calendar and review queues use still images only.
pub(crate) fn eligibility() -> String {
    media_scope(false, false)
}

// Share the exact count and eligibility rules between Home and the pair viewer.
fn review_pairs() -> String {
    let existing = eligibility().replace("asset.", "a.");
    let candidate = eligibility().replace("asset.", "b.").replace(
        "b.status='normal'",
        "b.status=CASE r.review_kind WHEN 'historical' THEN 'normal' ELSE 'review' END",
    );
    format!(
        "FROM similarity_reviews r
             JOIN assets a ON a.id=r.existing_asset_id
             JOIN assets b ON b.id=r.candidate_asset_id
             WHERE r.status='open' AND {existing} AND {candidate}"
    )
}

// Counts include waiting and failed videos so users can find and retry them.
// Viewers and other surfaces that require a readable poster stay ready-only.
fn listing_eligibility(safe_only: bool) -> String {
    media_predicate(true, safe_only, true)
}

fn gallery_eligibility(safe_only: bool) -> String {
    media_scope(true, safe_only)
}

fn media_scope(include_video: bool, safe_only: bool) -> String {
    media_predicate(include_video, safe_only, false)
}

fn media_predicate(include_video: bool, safe_only: bool, include_unprepared: bool) -> String {
    format!(
        "{} AND asset.import_source IS NOT 'favorite_cover'",
        valid_media(include_video, safe_only, include_unprepared)
    )
}

fn valid_media(include_video: bool, safe_only: bool, include_unprepared: bool) -> String {
    let mut media = format!("(asset.media_kind IN ('image','gif')
           AND ({EXTENSION_SQL}) IN ('jpg','jpeg','png','webp','gif')
           AND asset.thumbnail_relative_path='thumbnails/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.webp')");
    if safe_only {
        // Match auto_tags::CONTENT_RATING_SQL. Manual edits cannot authorize
        // display. Unknown ratings, ties with a stricter rating and video fail closed.
        media.push_str(
            " AND (SELECT tagged.tag FROM asset_auto_tags tagged
            JOIN auto_tag_vocabulary vocab ON vocab.tag=tagged.tag
            WHERE tagged.asset_id=asset.id AND vocab.category='rating'
            ORDER BY tagged.score DESC, tagged.tag='rating:g' ASC LIMIT 1)='rating:g'",
        );
    } else if include_video {
        let unprepared = if include_unprepared {
            " OR EXISTS (SELECT 1 FROM video_assets v WHERE v.asset_id=asset.id
                AND v.preparation_state IN ('pending','processing','failed') AND typeof(v.duration_ms)='integer' AND v.duration_ms>=0)"
        } else {
            ""
        };
        media.push_str(&format!(" OR (asset.media_kind='video'
            AND ({EXTENSION_SQL}) IN ('mp4','webm','mov')
            AND length(asset.id)>0 AND instr(asset.id,char(0))=0
            AND asset.id NOT GLOB '*[^0-9A-Za-z_-]*'
            AND (((asset.thumbnail_relative_path='video-media/'||asset.id||'/poster.webp'
                OR (asset.thumbnail_relative_path='video-media/'||asset.id||'/custom-'||
                       substr(asset.thumbnail_relative_path,-21,16)||'.webp'
                    AND substr(asset.thumbnail_relative_path,-21,16) NOT GLOB '*[^0-9a-f]*'))
            AND EXISTS (SELECT 1 FROM video_assets v WHERE v.asset_id=asset.id
                AND v.preparation_state='ready' AND typeof(v.duration_ms)='integer' AND v.duration_ms>=0)){unprepared}))"));
    }
    format!("asset.status='normal' AND ({media})
           AND typeof(asset.width)='integer' AND asset.width BETWEEN 1 AND 4294967295
           AND typeof(asset.height)='integer' AND asset.height BETWEEN 1 AND 4294967295
           AND length(asset.content_hash)=64 AND instr(asset.content_hash, char(0))=0
           AND asset.content_hash NOT GLOB '*[^0-9a-fA-F]*'
           AND asset.relative_path='assets/'||substr(asset.content_hash,1,2)||'/'||asset.content_hash||'.'||({EXTENSION_SQL})
           AND date(asset.collected_at, 'localtime') IS NOT NULL")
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

#[cfg(feature = "home-account")]
pub fn account_connection(root: &Path) -> Option<(Connection, Vec<File>)> {
    open(&local_root(root).ok()?).ok()
}

#[cfg(feature = "home-account")]
pub fn editor_connection(root: &Path) -> Option<(Connection, Vec<File>)> {
    guarded_reader(&local_root(root).ok()?.join("library.sqlite"), false).ok()
}

pub mod attention;
pub mod comics;
pub mod manga_picks;
pub mod picks;
mod post;
pub mod releases;
pub mod works;
pub use post::siblings;
mod tags;
#[cfg(feature = "home-account")]
pub(crate) use tags::editing_vocabulary;
pub use tags::{tags, vocabulary, Tag};
mod facts;
pub use facts::{common_people, facts, Facts, Person};
#[path = "asset_trash.rs"]
pub mod asset_trash;
mod series;
#[cfg(feature = "home-account")]
pub use series::series_group_counts;
#[path = "similarity_review.rs"]
pub mod similarity_review;
pub use series::{
    overview_people, series, series_places, PlaceKind, Series, SeriesEntry, SeriesPlace,
    SeriesSnapshot,
};
mod indices;
pub use indices::{artist_groups, groups, sidebar_counts};

#[derive(Clone)]
pub struct Group {
    pub icon_key: String,
    pub color_key: String,
    pub subtitle: String,
    pub aliases: Vec<String>,
    pub first_saved: String,
    pub last_saved: String,
    pub covers: Vec<Item>,
    pub id: String,
    pub name: String,
    pub depth: i32,
    pub count: i32,
}

// Keep empty destinations visible unless the rating filter restricts the index.
// UNION deduplicates membership at each ancestor for cross-linked assets.
pub struct FolderRow {
    pub id: String,
    pub name: String,
    pub depth: i32,
    pub count: i32,
    pub kind: String,
    pub icon_key: String,
    pub color_key: String,
    pub series: bool,
    pub pinned: bool,
    pub container: bool,
    pub originals: bool,
}

pub fn series_groups(root: &Path) -> Option<Vec<(String, String, String)>> {
    let (db, _guards) = open(&local_root(root).ok()?).ok()?;
    read_series_groups(&db).ok()
}

fn read_series_groups(db: &Connection) -> rusqlite::Result<Vec<(String, String, String)>> {
    let mut stmt = db.prepare(
        "SELECT series_id,id,name FROM character_groups ORDER BY series_id,position IS NULL,position,name,id",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    rows.collect()
}

pub fn folders(root: &Path, safe_only: bool) -> Result<Vec<FolderRow>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = listing_eligibility(safe_only);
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
        SELECT entry.id,entry.name,entry.parent_id,coalesce(totals.n,0),entry.kind,
               coalesce(entry.icon_key,''),coalesce(entry.color_key,''),
               EXISTS(SELECT 1 FROM character_series s WHERE s.classification_id=entry.id),
               EXISTS(SELECT 1 FROM json_each((SELECT value FROM notes_state WHERE key='pickerDisplay'),
                            '$.pinnedClassificationIds') p WHERE p.value=entry.id),
               EXISTS(SELECT 1 FROM classification_containers c WHERE c.classification_id=entry.id),
               EXISTS(SELECT 1 FROM classification_roles r WHERE r.classification_id=entry.id AND r.role='originals')
        FROM classification_entries AS entry LEFT JOIN totals ON totals.folder_id=entry.id
        LEFT JOIN json_each((SELECT value FROM notes_state WHERE key='pickerDisplay'),
                            '$.classificationOrderIds') pref ON pref.value=entry.id
        WHERE NOT ?1 OR totals.n>0
        ORDER BY entry.parent_id,pref.key IS NULL,pref.key,entry.name COLLATE NOCASE,entry.id"
    );
    let mut stmt = conn.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([safe_only], |row| {
            let parent: Option<String> = row.get(2)?;
            Ok((
                parent.unwrap_or_default(),
                FolderRow {
                    kind: row.get(4)?,
                    icon_key: row.get(5)?,
                    color_key: row.get(6)?,
                    series: row.get(7)?,
                    pinned: row.get(8)?,
                    container: row.get(9)?,
                    originals: row.get(10)?,
                    id: row.get(0)?,
                    name: row.get(1)?,
                    depth: 0,
                    count: row.get(3)?,
                },
            ))
        })
        .map_err(|_| CATALOG_ERROR)?;
    let mut children = std::collections::HashMap::<String, Vec<FolderRow>>::new();
    for row in rows {
        let (parent, entry) = row.map_err(|_| CATALOG_ERROR)?;
        children.entry(parent).or_default().push(entry);
    }
    Ok(flatten(
        children,
        |row| &row.id,
        |row, depth| row.depth = depth,
    ))
}

fn flatten<T>(
    mut children: std::collections::HashMap<String, Vec<T>>,
    id: impl Fn(&T) -> &str,
    set_depth: impl Fn(&mut T, i32),
) -> Vec<T> {
    let mut stack: Vec<_> = children
        .remove("")
        .unwrap_or_default()
        .into_iter()
        .rev()
        .map(|entry| (entry, 0))
        .collect();
    let mut result = Vec::new();
    while let Some((mut entry, depth)) = stack.pop() {
        set_depth(&mut entry, depth);
        if let Some(nested) = children.remove(id(&entry)) {
            stack.extend(nested.into_iter().rev().map(|child| (child, depth + 1)));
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
                     ELSE strftime('%w',asset.collected_at,'localtime') END,
                CASE WHEN asset.media_kind='video' THEN
                     (SELECT duration_ms FROM video_assets WHERE asset_id=asset.id) END,
                asset.thumbnail_relative_path, asset.source_url"
    )
}

#[cfg(feature = "home-account")]
pub fn video_update(root: &Path, id: &str) -> Option<Item> {
    let root = local_root(root).ok()?;
    let (db, _guards) = open(&root).ok()?;
    db.query_row(
        &format!(
            "SELECT {} FROM assets asset WHERE asset.id=?1 AND asset.media_kind='video' AND {}",
            listing_columns(),
            listing_eligibility(false)
        ),
        [id],
        |row| read_item(&root, row),
    )
    .ok()
}

fn listing_columns() -> String {
    let columns = item_columns();
    format!(
        "{columns}, CASE WHEN asset.media_kind='video' THEN
      CASE (SELECT preparation_state FROM video_assets WHERE asset_id=asset.id)
      WHEN 'pending' THEN 1 WHEN 'processing' THEN 2 WHEN 'failed' THEN 3 ELSE 0 END
      ELSE 0 END AS pilot_preparation"
    )
}

fn read_item(root: &Path, row: &rusqlite::Row<'_>) -> rusqlite::Result<Item> {
    // Reconstruct both paths from allowlisted components, never a raw path.
    let preparation = row
        .as_ref()
        .column_index("pilot_preparation")
        .ok()
        .map(|i| row.get::<_, i32>(i))
        .transpose()?
        .unwrap_or(0);
    let hash: String = row.get(5)?;
    let ext: String = row.get(6)?;
    let id: String = row.get(4)?;
    let duration_ms = row.get::<_, Option<i64>>(17)?.map(|ms| ms as u64);
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let prefix = &hash[..2];
    let thumbnail = if duration_ms.is_some() {
        if !matches!(ext.as_str(), "mp4" | "webm" | "mov")
            || id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if preparation != 0 {
            PathBuf::new()
        } else {
            let path: String = row.get(18)?;
            let name = path
                .strip_prefix(&format!("video-media/{id}/"))
                .ok_or(rusqlite::Error::InvalidQuery)?;
            if name != "poster.webp"
                && !name
                    .strip_prefix("custom-")
                    .and_then(|s| s.strip_suffix(".webp"))
                    .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                return Err(rusqlite::Error::InvalidQuery);
            }
            root.join("video-media").join(&id).join(name)
        }
    } else {
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif") {
            return Err(rusqlite::Error::InvalidQuery);
        }
        root.join("thumbnails")
            .join(prefix)
            .join(format!("{hash}.webp"))
    };
    Ok(Item {
        class_mark: String::new(),
        day: row.get(0)?,
        width: row.get(1)?,
        height: row.get(2)?,
        title: row.get(3)?,
        source: facts::source_url(&row.get::<_, Option<String>>(19)?.unwrap_or_default()),
        id,
        duration_ms,
        preparation,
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
        thumbnail,
    })
}

fn listing_error(error: rusqlite::Error) -> &'static str {
    match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked) => BUSY_ERROR,
        _ => CATALOG_ERROR,
    }
}

fn query(
    root: &Path,
    q: &Query,
    id: Option<&str>,
    limit: usize,
    series_total: Option<i32>,
) -> Result<Page, String> {
    read_listing(root, q, id, limit, series_total, None)
}

// Run the same unpaged selection as the gallery. Read only IDs and counts,
// without materializing thumbnails or applying a previous partner filter.
pub fn group_pictures(root: &Path, mut q: Query) -> Result<Vec<(String, i32)>, String> {
    if !q.series_filter.starts_with("target:") {
        return Err(CATALOG_ERROR.into());
    }
    q.together.clear();
    q.after = None;
    let mut counts = Vec::new();
    read_listing(root, &q, None, PAGE_SIZE, None, Some(&mut counts))?;
    Ok(counts)
}

fn read_listing(
    root: &Path,
    q: &Query,
    id: Option<&str>,
    limit: usize,
    series_total: Option<i32>,
    partners: Option<&mut Vec<(String, i32)>>,
) -> Result<Page, String> {
    let root = local_root(root)?;
    let mut eligible = media_predicate(
        q.area != 4 && q.media_filter != 1,
        q.safe_only,
        id.is_none(),
    );
    if let Some(range) = q.duration_range() {
        eligible.push_str(&format!(
            " AND asset.media_kind='video' AND EXISTS (
            SELECT 1 FROM video_assets v WHERE v.asset_id=asset.id AND v.duration_ms>={}",
            range.start
        ));
        if range.end != u64::MAX {
            eligible.push_str(&format!(" AND v.duration_ms<{}", range.end));
        }
        eligible.push(')');
    }
    let (conn, _guards) = open(&root)?;
    // SQLite retries short locks itself. Never hold folder navigation for
    // the default five seconds while a writer has exclusive access.
    if id.is_none() && q.after.is_none() && limit >= PAGE_SIZE {
        conn.busy_timeout(std::time::Duration::from_millis(350))
            .map_err(listing_error)?;
    }
    let columns = listing_columns();
    let style = crate::artist_data::style_scope(&root, &q.group_id, q.area, q.safe_only)?;
    let mut from = "assets AS asset".to_owned();
    let mut count_page = false;
    let (area_scope, folder_scope, bound_group) = if let Some(ids) = style.as_deref() {
        (
            "asset.id IN (SELECT value FROM json_each(?10))",
            "?8='' AND ?9 IN (0,1)".to_owned(),
            ids,
        )
    } else if q.series_filter.is_empty() && q.area == 0 && q.direct_only && !q.folder_id.is_empty()
    {
        // A sidebar click selects direct children. Avoid an optional recursive
        // predicate that forces a date scan even for a nearly empty folder.
        from = "(SELECT DISTINCT asset_id FROM asset_classifications WHERE classification_id=?8) matched
                CROSS JOIN assets AS asset ON asset.id=matched.asset_id".to_owned();
        count_page = q.after.is_none();
        (indices::scope(q)?, "?9".to_owned(), q.group_id.as_str())
    } else if q.series_filter.is_empty() {
        let area = indices::scope(q)?;
        (
            area,
            "(?8='' OR asset.id IN (
             WITH RECURSIVE scope(id) AS (
               SELECT ?8 UNION SELECT e.id FROM classification_entries AS e
               JOIN scope ON e.parent_id=scope.id WHERE NOT ?9
             ) SELECT asset_id FROM asset_classifications WHERE classification_id IN scope
           ))"
            .to_owned(),
            q.group_id.as_str(),
        )
    } else {
        let (scope, target) = series::scope(q)?;
        if q.series_filter == "all" {
            ("1", format!("asset.id IN ({scope})"), target)
        } else {
            // Drive narrow views from the selected members. A group can include
            // the same asset through several characters. CROSS JOIN keeps SQLite
            // from walking the entire date index to find the last few matches.
            from = format!(
                "(SELECT DISTINCT asset_id FROM ({scope})) matched
                           CROSS JOIN assets AS asset ON asset.id=matched.asset_id"
            );
            count_page = q.after.is_none();
            ("1", "1".to_owned(), target)
        }
    };
    if limit <= 12 && id.is_none() && q.after.is_none() {
        count_page = true;
    }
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
    // The final ID breaks ties at batch boundaries. Inserting a newer item
    // while the user is scrolling must not repeat or skip the preceding row.
    let resume = if q.after.is_some() {
        let key = match q.sort_mode {
            1 => "(asset.collected_at,asset.id) > (SELECT collected_at,id FROM assets WHERE id=?5)".to_owned(),
            2 => "(pilot_favorite,asset.collected_at,asset.id) < (SELECT EXISTS(SELECT 1 FROM asset_likes WHERE asset_id=?5),collected_at,id FROM assets WHERE id=?5)".to_owned(),
            3 => format!("(asset.content_hash < '{0:016x}',asset.content_hash,asset.id) > (SELECT content_hash < '{0:016x}',content_hash,id FROM assets WHERE id=?5)",q.shuffle_seed),
            _ => "(asset.collected_at,asset.id) < (SELECT collected_at,id FROM assets WHERE id=?5)".to_owned(),
        };
        format!(" AND {key}")
    } else {
        String::new()
    };
    // Apply the complete content-addressed path contract before LIMIT.
    // A rejected row must neither consume a page slot nor advertise another page.
    // Narrow views already sort all matches. Count them before LIMIT
    // without repeating the membership query for a second aggregate.
    let columns = if count_page && partners.is_none() {
        format!("{columns}, COUNT(*) OVER () AS pilot_matching")
    } else {
        columns
    };
    let search = q.search.trim();
    let saved = search
        .strip_prefix("저장일 ")
        .filter(|v| chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok());
    let rated = q
        .rated
        .as_ref()
        .map(|ids| serde_json::to_string(ids).unwrap());
    let term = if rated.is_some() {
        "asset.id IN (SELECT value FROM json_each(?2))"
    } else if saved.is_some() {
        "date(asset.collected_at,'localtime')=?2"
    } else {
        "?2='' OR instr(lower(asset.title), lower(?2))
                      OR instr(lower(asset.original_name), lower(?2))
                      OR instr(lower(asset.creator_name), lower(?2))
                      OR instr(lower(asset.creator_handle), lower(?2))"
    };
    let filtered = format!(
        "SELECT {columns}
         FROM {from}
         WHERE {scope} AND ({area_scope}) {tag_scope}
           AND ({term})
           AND (?3=0 OR pilot_favorite)
           AND (?6=0 OR (?6=1 AND asset.media_kind IN ('image','gif')) OR (?6=2 AND asset.media_kind='video'))
           AND (?7=0
                OR (?7=1 AND asset.width*5 >= asset.height*4 AND asset.width*4 <= asset.height*5)
                OR (?7=2 AND asset.width*4 > asset.height*5)
                OR (?7=3 AND asset.width*5 < asset.height*4))
           AND {eligible}
           AND {folder_scope}"
    );
    let args = params![
        id,
        rated.as_deref().or(saved).unwrap_or(search),
        q.favorite,
        (limit + usize::from(limit >= PAGE_SIZE)) as i64,
        &q.after,
        q.media_filter,
        q.aspect,
        &q.folder_id,
        q.direct_only,
        bound_group,
    ];
    let mut bound = args.to_vec();
    if !q.tags.is_empty() {
        bound.push(&tags::DICTIONARY);
        for (key, _) in &q.tags {
            bound.push(key);
        }
    }
    let classes = if !q.series_filter.is_empty() {
        q.series_snapshot
            .get(&conn, &root, &q.folder_id)
            .map_err(listing_error)?
    } else {
        Default::default()
    };
    let projection;
    if !matches!(q.series_filter.as_str(), "" | "all" | "needs_review") {
        projection = series::projected(&classes, &q.series_filter);
        bound.push(&projection);
        if !q.together.is_empty() && q.series_filter.starts_with("target:") {
            bound.push(&q.together);
        }
    }
    if let Some(counts) = partners {
        let sql = series::group_picture_sql(&filtered, bound.len());
        let mut stmt = conn.prepare(&sql).map_err(listing_error)?;
        *counts = stmt
            .query_map(bound.as_slice(), |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(listing_error)?
            .collect::<rusqlite::Result<_>>()
            .map_err(listing_error)?;
        return Ok(Page {
            items: vec![],
            more: false,
            matching: None,
        });
    }
    let sql = format!("{filtered}{resume} ORDER BY {order} LIMIT ?4");
    let mut statement = conn.prepare(&sql).map_err(listing_error)?;
    let mut matched = None;
    let rows = statement
        .query_map(bound.as_slice(), |row| {
            if count_page && matched.is_none() {
                matched = Some(row.get::<_, i32>("pilot_matching")?);
            }
            read_item(&root, row)
        })
        .map_err(listing_error)?;
    let mut items = rows
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(listing_error)?;
    let more = items.len() > limit;
    items.truncate(limit);
    if !q.safe_only {
        for item in &mut items {
            if let Some(class) = classes.get(&item.id) {
                item.class_mark = class.mark(&q.series_filter);
            }
        }
    }
    let matching = if count_page {
        Some(matched.unwrap_or_default())
    } else if q.after.is_some() {
        None
    } else if !more {
        Some(items.len() as i32)
    } else if q.area == 0
        && q.search.is_empty()
        && q.tags.is_empty()
        && !q.favorite
        && (q.folder_id.is_empty()
            || (q.series_filter == "all" && series_total.is_some_and(|n| n > limit as i32)))
        && q.media_filter == 0
        && q.aspect == 0
        && q.duration_range().is_none()
    {
        // The sidebar already counted this full series subtree, using the
        // same eligibility rules. Filtered views and refreshes still recount.
        series_total.filter(|_| q.series_filter == "all")
    } else {
        // Only a multi-page filtered view needs a separate aggregate. Reuse
        // every predicate, including tag exclusions and descendant membership.
        Some(
            conn.query_row(
                &format!("SELECT count(*) FROM ({filtered})"),
                bound.as_slice(),
                |r| r.get(0),
            )
            .map_err(listing_error)?,
        )
    };
    Ok(Page {
        items,
        more,
        matching,
    })
}

pub fn preview_matches(root: &Path, q: &Query) -> Result<Page, String> {
    query(root, q, None, 7, None)
}
