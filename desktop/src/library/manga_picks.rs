//! Read the two Today Pick pools from the installed catalog. No remote fallback.
use super::{checked_file, local_root, open, CATALOG_ERROR};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub struct Pick {
    pub key: String,
    pub pages: i32,
    pub last_page: i32,
    pub marked: bool,
    pub title: String,
    pub origin: &'static str,
    pub detail: String,
    pub info: String,
    pub cover: Option<Vec<u8>>,
}

// Match catalog_visibility::append_visibility_predicates for revealBlocked=false.
const VISIBLE: &str = "work.Expunged=0
    AND NOT EXISTS(SELECT 1 FROM main.online_catalog_hidden_categories h
                   WHERE h.category=work.Category)
    AND NOT EXISTS(SELECT 1 FROM catalog.Tags t JOIN main.online_catalog_blocked_tags b
                   ON b.namespace=t.Namespace AND b.value=t.Value WHERE t.WorkId=work.Id)";
const KOREAN: &str = "EXISTS(SELECT 1 FROM catalog.Tags t WHERE t.WorkId=work.Id
                          AND t.Namespace='language' AND t.Value='korean')";

// Keep read-only WAL handling consistent with library::open. Retain the guards
// through the last SQLite read and never ask SQLite to recover a journal.
pub(super) fn attach(db: &rusqlite::Connection, dir: &Path) -> Result<Vec<File>, String> {
    let path = dir.join("kdata.db");
    if !matches!(dir.join("kdata.db-journal").symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
    {
        return Err(CATALOG_ERROR.into());
    }
    let mut file = checked_file(&path).map_err(|_| CATALOG_ERROR)?;
    let mut header = [0u8; 20];
    file.read_exact(&mut header).map_err(|_| CATALOG_ERROR)?;
    let mut guards = vec![file];
    if header[18] == 2 || header[19] == 2 {
        for name in ["kdata.db-wal", "kdata.db-shm"] {
            guards.push(checked_file(&dir.join(name)).map_err(|_| CATALOG_ERROR)?);
        }
    }
    let mut url = url::Url::from_file_path(path).map_err(|_| CATALOG_ERROR)?;
    url.set_query(Some("mode=ro&readonly_shm=1"));
    db.execute("ATTACH DATABASE ?1 AS catalog", [url.as_str()])
        .map_err(|_| CATALOG_ERROR)?;
    Ok(guards)
}

pub(super) fn cover(root: &Path, id: i64, raw: &str) -> Option<Vec<u8>> {
    // Same validated URL and cache key as online_catalog and remote_media.
    let url = url::Url::parse(raw).ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || !(host == "ehgt.org" || host.ends_with(".ehgt.org"))
    {
        return None;
    }
    let mut hash: u128 = 0xcbf2_9ce4_8422_2325_9368_93ba_a7d3_c8d4;
    for byte in raw.bytes() {
        hash = (hash ^ u128::from(byte)).wrapping_mul(0x1000_0000_0000_0000_0000_0000_0000_013b);
    }
    let path = root
        .join("cache/remote-manga/catalog-thumbs/kHentai")
        .join(format!("{id}-{hash:x}.bin"));
    let file = checked_file(&path).ok()?;
    let mut bytes = Vec::new();
    const MAX: u64 = 8 * 1024 * 1024;
    file.take(MAX + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX).then_some(bytes)
}

/// A single shuffled pool supplies the whole row. For a slot replacement,
/// include all visible keys in `exclude` alongside the user's exclusions.
pub fn draw_many(
    root: &Path,
    source: i32,
    recent: &[String],
    exclude: &[String],
    limit: usize,
) -> Result<Vec<Pick>, String> {
    if limit == 0 {
        return Ok(Vec::new());
    }
    let root = local_root(root)?;
    let dir = root.join("catalogs");
    if matches!(dir.join("kdata.db").symlink_metadata(), Err(e) if e.kind()==io::ErrorKind::NotFound)
    {
        return Ok(Vec::new());
    }
    let (db, _guards) = open(&root)?;
    let _catalog = attach(&db, &dir)?;
    // TodayPickView fetches 2x60 visible Korean weekly groups and 2x80
    // bookmarks in any language. Use the latest eligible post as the clock
    // for an offline catalog, capped at today. Keep one version per group.
    // Bound the date scan and each reverse lookup. Without the group index,
    // SQLite may scan the entire provider once for each selected group.
    let sql = format!("WITH
      hot AS MATERIALIZED (
        SELECT work.Id, work.Views, work.Posted, m.group_id
        FROM catalog.Works work INDEXED BY IdxWorksPosted CROSS JOIN main.online_catalog_group_members m
          ON m.provider='kHentai' AND m.catalog_work_id=work.Id
        WHERE {VISIBLE} AND {KOREAN} AND work.Posted >=
          (SELECT min(?1,work.Posted) - 604800 FROM catalog.Works work INDEXED BY IdxWorksPosted
           WHERE {VISIBLE} AND {KOREAN} ORDER BY work.Posted DESC LIMIT 1)
      ), saved AS MATERIALIZED (
        SELECT work.Id, work.Posted, m.group_id, julianday(b.created_at) AS added
        FROM main.online_catalog_bookmarks b CROSS JOIN catalog.Works work ON work.Id=CAST(b.work_id AS INTEGER)
        CROSS JOIN main.online_catalog_group_members m ON m.provider=b.provider AND m.work_id=b.work_id
        WHERE b.provider='kHentai' AND CAST(work.Id AS TEXT)=b.work_id AND {VISIBLE}
      ), weekly AS (
        SELECT group_id FROM hot WHERE ?2<>2 GROUP BY group_id
        ORDER BY max(Views) DESC,max(Posted) DESC,max(Id) DESC LIMIT 120
      ), marked AS (
        SELECT group_id FROM saved WHERE ?2<>1 GROUP BY group_id
        ORDER BY max(added) DESC,max(Posted) DESC,max(Id) DESC LIMIT 160
      ), pool AS (
        SELECT group_id FROM weekly UNION SELECT group_id FROM marked
      )
      SELECT work.Id, work.Title, work.FileCount,work.Views,work.Posted,work.Thumb,
        p.group_id IN weekly, p.group_id IN (SELECT group_id FROM saved),
        (SELECT group_concat(t.Value, ' · ') FROM catalog.Tags t WHERE t.WorkId=work.Id AND t.Namespace='artist'),
        (SELECT group_concat(t.Value, ' · ') FROM catalog.Tags t WHERE t.WorkId=work.Id AND t.Namespace='language'),
        EXISTS (SELECT 1 FROM main.online_catalog_bookmarks b WHERE b.provider='kHentai' AND b.work_id=CAST(work.Id AS TEXT))
      FROM pool p CROSS JOIN catalog.Works work ON work.Id=(
        SELECT w.Id FROM main.online_catalog_group_members m INDEXED BY online_catalog_group_members_reverse CROSS JOIN catalog.Works w ON w.Id=m.catalog_work_id
        WHERE m.provider='kHentai' AND m.group_id=p.group_id AND
          ((w.Id IN (SELECT Id FROM hot) AND p.group_id IN weekly)
            OR (w.Id IN (SELECT Id FROM saved) AND p.group_id IN marked))
        ORDER BY (m.work_id=coalesce((SELECT pref.selected_work_id FROM online_catalog_group_preferences pref
          JOIN online_catalog_group_members a ON pref.provider=a.provider AND pref.anchor_work_id=a.work_id
          WHERE a.provider=m.provider AND a.group_id=m.group_id ORDER BY pref.edit_revision DESC LIMIT 1),'')) DESC,
          EXISTS(SELECT 1 FROM catalog.Tags t WHERE t.WorkId=w.Id AND t.Namespace='language' AND t.Value='korean') DESC,
          m.thumbnail_valid DESC,m.completeness DESC,m.lineage_terminal DESC,w.Id DESC LIMIT 1)
      ORDER BY random()");
    let mut stmt = db.prepare(&sql).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map(
            rusqlite::params![chrono::Utc::now().timestamp(), source],
            |r| {
                let id: i64 = r.get(0)?;
                let pages: i64 = r.get(2)?;
                let views: i64 = r.get(3)?;
                let posted: i64 = r.get(4)?;
                let url: Option<String> = r.get(5)?;
                let origin = match (r.get::<_, bool>(6)?, r.get::<_, bool>(7)?) {
                    (true, true) => "주간 인기 · 북마크",
                    (true, false) => "주간 인기",
                    _ => "북마크",
                };
                let artist: Option<String> = r.get(8)?;
                let language: Option<String> = r.get(9)?;
                let date = chrono::DateTime::from_timestamp(posted, 0)
                    .map(|d| d.format("%Y.%m.%d").to_string())
                    .unwrap_or_default();
                let mut details = vec![format!("{pages}쪽"), format!("조회 {views}회")];
                if !date.is_empty() {
                    details.push(date);
                }
                let info = [artist, language]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  ·  ");
                Ok((
                    id,
                    url,
                    Pick {
                        key: format!("manga:kHentai:{id}"),
                        pages: pages.max(0).min(i32::MAX as i64) as i32,
                        last_page: 0,
                        marked: r.get(10)?,
                        title: r.get(1)?,
                        origin,
                        detail: details.join("  ·  "),
                        info,
                        cover: None,
                    },
                ))
            },
        )
        .map_err(|_| CATALOG_ERROR)?;
    // The SQL union yields one representative per group. Keep recent
    // candidates in draw order as a fallback for small pools.
    let mut selected = Vec::new();
    let mut repeats = Vec::new();
    for row in rows {
        let row = row.map_err(|_| CATALOG_ERROR)?;
        if exclude.contains(&row.2.key) {
            continue;
        }
        if recent.contains(&row.2.key) {
            if repeats.len() < limit {
                repeats.push(row);
            }
        } else {
            selected.push(row);
            if selected.len() == limit {
                break;
            }
        }
    }
    // Finish the catalog read before touching any artwork files.
    drop(stmt);
    Ok(selected
        .into_iter()
        .chain(repeats)
        .take(limit)
        .map(|(id, url, mut pick)| {
            #[cfg(feature = "home-account")]
            {
                pick.last_page = app_lib::library::MemoEditor::catalog_position_on(&db, id as u64)
                    .ok()
                    .flatten()
                    .filter(|n| *n > 0 && *n <= pick.pages as u32)
                    .unwrap_or_default() as i32;
            }
            pick.cover = url.as_deref().and_then(|raw| cover(&root, id, raw));
            pick
        })
        .collect())
}
