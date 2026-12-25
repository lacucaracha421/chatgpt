//! Public work metadata and local cover art for the read-only PC collection browser.
use super::{checked_file, local_root, open, refresh, CATALOG_ERROR};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Credit {
    pub id: String,
    pub name: String,
    pub order: i64,
}

#[derive(Clone)]
pub struct Work {
    pub cast: Vec<Credit>,
    pub volumes: Vec<Volume>,
    pub id: String,
    pub title: String,
    pub score: Option<f64>,
    pub showcase: Option<i64>,
    pub release_key: Option<u32>,
    pub created: String,
    pub updated: String,
    pub kind: String,
    pub subtitle: String,
    pub facts: Vec<(String, String)>,
    pub description: String,
    pub status: String,
    pub memo: String,
    pub owned_platform: String,
    pub has_spine: bool,
    pub prints: Prints,
}

// Collections.description holds personal notes. Only project the public overview.
const WORKS: &str = "
    SELECT id, name, type, original_title, my_score, created_at, updated_at, showcase, showcase_order, CAST(year AS TEXT) AS year_text,
           collections.release_date, author, director, developer, publisher, platforms,
           production_company, genres, overview, description AS personal_memo, runtime_minutes,
           av.product_code AS av_code, av.maker AS av_maker, av.release_date AS av_date,
           av.label AS av_label, av.series AS av_series, av.title_ja AS av_title,
           av.genres_json AS av_genres,
           (SELECT status FROM collection_pc_records WHERE collection_id=collections.id) AS pc_status,
           (SELECT owned_platform FROM collection_pc_records WHERE collection_id=collections.id) AS owned_platform,
           EXISTS(SELECT 1 FROM collection_work_artworks WHERE collection_id=collections.id AND kind='spine') AS has_spine
    FROM collections LEFT JOIN collection_av_details av ON av.collection_id=collections.id
    WHERE (type IN ('manga','game','movie') OR (?1 AND type='av')) AND legacy_kind IS NOT 'gacha'
    ORDER BY updated_at DESC, id";

pub fn date_key(date: &str) -> Option<u32> {
    let value = date.replace('-', "");
    let scale = match value.len() {
        4 => 10_000,
        6 => 100,
        8 => 1,
        _ => return None,
    };
    Some(value.parse::<u32>().ok()? * scale)
}

fn work(row: &rusqlite::Row<'_>) -> rusqlite::Result<Work> {
    let text = |key: &str| -> rusqlite::Result<String> {
        Ok(row
            .get::<_, Option<String>>(key)?
            .unwrap_or_default()
            .trim()
            .to_owned())
    };
    let title = text("name")?;
    let year = text("year_text")?;
    let release = text("release_date")?;
    let release_key = date_key(&release)
        .or_else(|| date_key(&text("av_date").ok()?))
        .or_else(|| date_key(&year));
    let mut original = text("original_title")?;
    if original.is_empty() && text("type")? == "av" {
        original = text("av_title")?;
    }
    let mut facts = Vec::new();
    let mut add = |label: &str, value: String| {
        if !value.is_empty() {
            facts.push((label.to_owned(), value));
        }
    };
    if original != title {
        add("원제", original);
    }
    let (kind, credit) = match text("type")?.as_str() {
        "manga" => {
            let author = text("author")?;
            add("작가", author.clone());
            add("출판사", text("publisher")?);
            add("발매일", release);
            ("만화", author)
        }
        "game" => {
            let developer = text("developer")?;
            add("개발사", developer.clone());
            add("배급사", text("publisher")?);
            add("출시일", release);
            let platforms = text("platforms")?;
            add("플랫폼", platforms.clone());
            (
                "게임",
                if platforms.is_empty() {
                    developer
                } else {
                    platforms
                },
            )
        }
        "av" => {
            add("품번", text("av_code")?);
            let maker = text("av_maker")?;
            add("제작사", maker.clone());
            let date = text("av_date")?;
            add("발매일", if date.is_empty() { release } else { date });
            add("시리즈", text("av_series")?);
            add("레이블", text("av_label")?);
            ("AV", maker)
        }
        "movie" => {
            let director = text("director")?;
            add("감독", director.clone());
            add("제작사", text("production_company")?);
            add("공개일", release);
            if let Some(minutes) = row
                .get::<_, Option<i64>>("runtime_minutes")?
                .filter(|m| *m > 0)
            {
                add("상영 시간", format!("{minutes}분"));
            }
            ("영화", director)
        }
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let genres = text("genres")?;
    #[cfg(feature = "home-account")]
    let genres = if kind == "AV" {
        match serde_json::from_str::<Vec<String>>(&text("av_genres")?) {
            Ok(tags) if !tags.is_empty() => app_lib::library::MemoEditor::pc_av_genre_names(&tags),
            _ => genres,
        }
    } else {
        genres
    };
    add("장르", genres);
    Ok(Work {
        cast: Vec::new(),
        volumes: Vec::new(),
        id: row.get("id")?,
        title,
        score: row.get("my_score")?,
        showcase: if row.get::<_, bool>("showcase")? {
            Some(
                row.get::<_, Option<i64>>("showcase_order")?
                    .unwrap_or(i64::MAX),
            )
        } else {
            None
        },
        release_key,
        created: text("created_at")?,
        updated: text("updated_at")?,
        kind: kind.into(),
        subtitle: [credit, year]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        facts,
        description: text("overview")?,
        status: text("pc_status")?,
        memo: text("personal_memo")?,
        owned_platform: text("owned_platform")?,
        has_spine: row.get("has_spine")?,
        prints: Prints::default(),
    })
}

#[cfg(feature = "home-account")]
pub fn related(root: &Path, id: &str) -> Result<serde_json::Value, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    app_lib::library::MemoEditor::pc_av_related(&conn, id).map_err(str::to_owned)
}

pub fn read(root: &Path, include_av: bool) -> Result<Vec<Work>, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let mut stmt = conn.prepare(WORKS).map_err(|_| CATALOG_ERROR)?;
    let rows = stmt
        .query_map([include_av], work)
        .map_err(|_| CATALOG_ERROR)?;
    let mut items = rows
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| CATALOG_ERROR)?;
    // The backdrop has to be on screen with the work, so find its file here.
    // The preferred artwork comes last and replaces the others.
    let mut heroes = std::collections::HashMap::new();
    let mut art = conn
        .prepare(
            "SELECT c.id,a.id,a.relative_path,a.mime_type
             FROM collections c JOIN collection_work_artworks a ON a.collection_id=c.id
             WHERE c.type IN ('game','movie','av') AND c.legacy_kind IS NOT 'gacha'
               AND a.selected=1 AND (a.kind='hero' OR (c.type IN ('movie','av') AND a.kind='backdrop'))
             ORDER BY a.kind='hero', a.id DESC",
        )
        .map_err(|_| CATALOG_ERROR)?;
    let entries = art
        .query_map([], |r| {
            let id: String = r.get(0)?;
            let path = artwork_path(
                &root,
                &id,
                &r.get::<_, String>(1)?,
                &r.get::<_, String>(2)?,
                &r.get::<_, String>(3)?,
            );
            Ok((id, path))
        })
        .map_err(|_| CATALOG_ERROR)?;
    for (id, path) in entries.flatten() {
        heroes.insert(id, path);
    }
    for work in &mut items {
        work.prints.hero = heroes.remove(&work.id).flatten();
    }
    if include_av {
        // One read for the entire cast list. Reuse the same snapshot for
        // every filter and grouping change, without loading portrait data.
        let mut cast = std::collections::HashMap::<String, Vec<Credit>>::new();
        let mut credits = conn
            .prepare(
                "SELECT r.collection_id,r.person_id,p.display_name,MIN(r.sort_order)
             FROM collection_person_relations r
             JOIN collections c ON c.id=r.collection_id AND c.type='av'
             JOIN collection_people p ON p.id=r.person_id
             WHERE r.role='performer' GROUP BY r.collection_id,r.person_id",
            )
            .map_err(|_| CATALOG_ERROR)?;
        let entries = credits
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    Credit {
                        id: r.get(1)?,
                        name: r.get(2)?,
                        order: r.get(3)?,
                    },
                ))
            })
            .map_err(|_| CATALOG_ERROR)?;
        for row in entries {
            let (work, person) = row.map_err(|_| CATALOG_ERROR)?;
            cast.entry(work).or_default().push(person);
        }
        for w in &mut items {
            if let Some(people) = cast.remove(&w.id) {
                w.cast = people;
            }
        }
        // Resolve case prints on the catalog connection. Opening SQLite once
        // per tile is slower than loading the entire cached first row.
        let mut cover = conn
            .prepare(
                "SELECT id,relative_path,mime_type FROM collection_work_artworks
            WHERE collection_id=?1 AND kind='cover' AND selected=1 LIMIT 1",
            )
            .map_err(|_| CATALOG_ERROR)?;
        let mut side = conn.prepare(CASE_ART).map_err(|_| CATALOG_ERROR)?;
        for work in items
            .iter_mut()
            .filter(|w| matches!(w.kind.as_str(), "게임" | "AV"))
        {
            let id = work.id.as_str();
            let path = |row: &rusqlite::Row<'_>| {
                Ok(artwork_path(
                    &root,
                    id,
                    &row.get::<_, String>(0)?,
                    &row.get::<_, String>(1)?,
                    &row.get::<_, String>(2)?,
                ))
            };
            work.prints.cover = cover.query_row([id], path).ok().flatten();
            if work.has_spine {
                work.prints.side = side.query_row([id, "spine"], path).ok().flatten();
            }
        }
    }
    Ok(items)
}

#[derive(Clone, Default)]
pub struct Prints {
    cover: Option<PathBuf>,
    side: Option<PathBuf>,
    pub hero: Option<PathBuf>,
}

// Same precedence as COLLECTION_SUMMARY_SQL. The volume must refer to its own
// work's cover. Never use a local source preview, hero or backdrop as a cover.
const COVER: &str = "
    SELECT a.id, a.relative_path, a.mime_type, coalesce(
        (SELECT l.asset_id FROM collection_assets l
         JOIN assets s ON s.id=l.asset_id
         WHERE l.collection_id=c.id AND l.asset_id=c.cover_asset_id AND s.status='normal'),
        (SELECT l.asset_id FROM collection_assets l
         CROSS JOIN assets s ON s.id=l.asset_id
         WHERE l.collection_id=c.id AND s.status='normal'
         ORDER BY l.added_at,l.asset_id LIMIT 1)
    ), a.kind='volume_cover'
    FROM collections c
    LEFT JOIN collection_work_artworks a ON a.collection_id=c.id AND a.id=coalesce(
        (SELECT id FROM collection_work_artworks
         WHERE collection_id=c.id AND kind='cover' AND selected=1 LIMIT 1),
        (SELECT v.cover_artwork_id FROM collection_volumes v
         JOIN collection_work_artworks va ON va.id=v.cover_artwork_id
             AND va.collection_id=v.collection_id AND va.kind IN ('cover','volume_cover')
         LEFT JOIN collection_volume_ranges r ON r.collection_id=v.collection_id
         WHERE c.type='manga' AND v.collection_id=c.id
           AND (r.restart_numbering OR r.min_volume IS NULL OR v.volume_number>=r.min_volume)
           AND (r.restart_numbering OR r.max_volume IS NULL OR v.volume_number<=r.max_volume)
         ORDER BY v.edition_index,v.sort_order,v.volume_number,va.id LIMIT 1)
    )
    WHERE c.id=?1 AND c.type IN ('manga','game','movie','av') AND c.legacy_kind IS NOT 'gacha'";

fn artwork_uuid(stem: &str) -> bool {
    stem.len() == 36
        && stem.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => matches!(b, b'8' | b'9' | b'a' | b'b'),
            _ => b.is_ascii_hexdigit(),
        })
}

fn artwork_path(root: &Path, id: &str, art: &str, relative: &str, mime: &str) -> Option<PathBuf> {
    // Both local and authority media paths have a fixed layout. Never join a
    // database path or accept path separators, drive letters or stream names.
    let safe = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if !safe(id) || !safe(art) {
        return None;
    }
    let ext = match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        _ => return None,
    };
    let base = root.join("work-artwork");
    if let Some(name) = relative.strip_prefix(&format!("work-artwork/{id}/")) {
        // A provider upsert preserves the artwork row ID but writes the
        // replacement under a fresh UUID in the same work directory.
        let stem = name.strip_suffix(&format!(".{ext}"))?;
        if stem == art || artwork_uuid(stem) {
            return Some(base.join(id).join(format!("{stem}.{ext}")));
        }
    }
    let hash = relative
        .strip_prefix(&format!("work-artwork/authority/{id}/{art}-"))?
        .strip_suffix(&format!(".{ext}"))?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(
        base.join("authority")
            .join(id)
            .join(format!("{art}-{hash}.{ext}")),
    )
}

// A reassigned volume may retain its former directory. The caller has joined
// the volume to its own artwork. Only accept an unused UUID directory and a
// filename matching that artwork's UUID, never another live work's folder.
fn volume_cover_path(
    conn: &rusqlite::Connection,
    root: &Path,
    id: &str,
    art: &str,
    relative: &str,
    mime: &str,
) -> Option<PathBuf> {
    artwork_path(root, id, art, relative, mime).or_else(|| {
        let (old, file) = relative.strip_prefix("work-artwork/")?.split_once('/')?;
        if !artwork_uuid(old) || !artwork_uuid(art) || file.split_once('.')?.0 != art {
            return None;
        }
        let live: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM collections WHERE id=?1 COLLATE NOCASE)",
                [old],
                |r| r.get(0),
            )
            .ok()?;
        if live {
            return None;
        }
        artwork_path(root, old, art, relative, mime)
    })
}

pub fn cover(root: &Path, id: &str) -> Option<Vec<u8>> {
    read_artwork(&cover_path(root, id)?)
}

fn cover_path(root: &Path, id: &str) -> Option<PathBuf> {
    let root = local_root(root).ok()?;
    let (conn, _guards) = open(&root).ok()?;
    let (art, relative, mime, asset, volume) = conn
        .query_row(COVER, [id], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, Option<bool>>(4)?.unwrap_or(false),
            ))
        })
        .ok()?;
    let path = if let Some(art) = art {
        if volume {
            volume_cover_path(&conn, &root, id, &art, &relative?, &mime?)?
        } else {
            artwork_path(&root, id, &art, &relative?, &mime?)?
        }
    } else {
        refresh(&root, &asset?).ok()??.thumbnail
    };
    Some(path)
}

// Match collection_shelf_cases, including its first available print when
// the work has no explicit choice. Never borrow a spine from another work.
pub fn case_art(root: &Path, id: &str, kind: &str) -> Option<Vec<u8>> {
    read_artwork(&case_path(root, id, kind)?)
}

const CASE_ART: &str = "SELECT a.id, a.relative_path, a.mime_type
         FROM collections c JOIN collection_work_artworks a ON a.collection_id=c.id
         WHERE c.id=?1 AND c.type IN ('game','av') AND c.legacy_kind IS NOT 'gacha' AND a.kind=?2
         ORDER BY a.selected DESC,a.created_at,a.id LIMIT 1";

fn case_path(root: &Path, id: &str, kind: &str) -> Option<PathBuf> {
    if !matches!(kind, "spine" | "back") {
        return None;
    }
    let root = local_root(root).ok()?;
    let (conn, _guards) = open(&root).ok()?;
    let (art, relative, mime): (String, String, String) = conn
        .query_row(CASE_ART, [id, kind], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .ok()?;
    artwork_path(&root, id, &art, &relative, &mime)
}

// The stage uses the chosen hero, or a film's chosen backdrop. It never
// substitutes either for a cover or opens provider URLs and local source paths.
pub fn hero(work: &Work) -> Option<Vec<u8>> {
    read_artwork(work.prints.hero.as_deref()?)
}

// Try only managed artwork for this work. A stale or undecodable alternative
// must not prevent the next candidate from being considered.
pub fn case_extras(root: &Path, id: &str) -> Option<impl Iterator<Item = (bool, Vec<u8>)>> {
    let root = local_root(root).ok()?;
    let paths = {
        let (conn, _guards) = open(&root).ok()?;
        let mut stmt=conn.prepare(
            "SELECT a.id,a.relative_path,a.mime_type,a.kind='screenshot' FROM collection_work_artworks a
             JOIN collections c ON c.id=a.collection_id
             WHERE c.id=?1 AND c.type IN ('game','av') AND c.legacy_kind IS NOT 'gacha'
               AND (a.kind IN ('screenshot','backdrop') OR (a.kind IN ('hero','cover') AND a.selected=0))
             ORDER BY CASE a.kind WHEN 'hero' THEN 0 WHEN 'backdrop' THEN 1 WHEN 'screenshot' THEN 2 ELSE 3 END,
               a.width*a.height DESC, a.id"
        ).ok()?;
        let rows = stmt
            .query_map([id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, bool>(3)?,
                ))
            })
            .ok()?;
        rows.flatten()
            .filter_map(|(art, path, mime, shot)| {
                Some((shot, artwork_path(&root, id, &art, &path, &mime)?))
            })
            .collect::<Vec<_>>()
    };
    Some(
        paths
            .into_iter()
            .filter_map(|(shot, path)| Some((shot, read_artwork(&path)?))),
    )
}

// Keep the catalog light. Only decode covers or scans in a visible shelf
// window or on the selected volume, after releasing the database guards.
#[derive(Clone, Default)]
pub struct Volume {
    pub edition: i32,
    pub number: String,
    pub owned: bool,
    cover: Option<PathBuf>,
    side: Option<PathBuf>,
    back: Option<PathBuf>,
}
impl Volume {
    pub fn cover(&self) -> Option<Vec<u8>> {
        read_artwork(self.cover.as_deref()?)
    }
    pub fn side(&self) -> Option<Vec<u8>> {
        read_artwork(self.side.as_deref()?)
    }
    pub fn back(&self) -> Option<Vec<u8>> {
        read_artwork(self.back.as_deref()?)
    }
    pub fn sample(n: usize) -> Self {
        Self {
            number: n.to_string(),
            ..Default::default()
        }
    }
}

pub fn load_volumes(root: &Path, works: &mut [Work]) -> Result<(), String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let single = (works.len() == 1).then(|| works[0].id.clone());
    let mut books = works
        .iter_mut()
        .filter(|w| w.kind == "만화")
        .map(|w| (w.id.as_str(), &mut w.volumes))
        .collect::<std::collections::HashMap<_, _>>();
    if books.is_empty() {
        return Ok(());
    }
    let mut stmt=conn.prepare(
        "SELECT v.collection_id,a.id,a.relative_path,a.mime_type,v.volume_number,
                s.isbn13,coalesce(scan.side,0),coalesce(scan.back,0),coalesce(o.physical OR o.digital,0),v.edition_index
         FROM collection_volumes v
         JOIN collections c ON c.id=v.collection_id
         JOIN collection_work_artworks a ON a.id=v.cover_artwork_id AND a.collection_id=v.collection_id
         LEFT JOIN collection_volume_ranges r ON r.collection_id=v.collection_id
         LEFT JOIN collection_volume_sources s ON s.collection_id=v.collection_id AND s.volume_number=v.volume_number
            AND s.provider=(SELECT p.provider FROM collection_volume_sources p
                WHERE p.collection_id=v.collection_id AND p.volume_number=v.volume_number
                AND p.provider IN ('kakao','aladin') ORDER BY p.provider='kakao' DESC LIMIT 1)
         LEFT JOIN manga_spine_scans scan ON scan.isbn13=s.isbn13
         LEFT JOIN collection_volume_ownership o ON o.collection_id=v.collection_id
             AND o.edition_index=v.edition_index AND o.volume_number=v.volume_number
         WHERE (?1 IS NULL OR v.collection_id=?1) AND c.type='manga' AND c.legacy_kind IS NOT 'gacha'
           AND a.kind IN ('cover','volume_cover')
           AND (r.restart_numbering OR r.min_volume IS NULL OR v.volume_number>=r.min_volume)
           AND (r.restart_numbering OR r.max_volume IS NULL OR v.volume_number<=r.max_volume)
         ORDER BY v.collection_id,v.edition_index,v.sort_order,v.volume_number,v.id"
    ).map_err(|_|CATALOG_ERROR)?;
    let records = stmt
        .query_map([single], |row| {
            let id: String = row.get(0)?;
            let art: String = row.get(1)?;
            let relative: String = row.get(2)?;
            let mime: String = row.get(3)?;
            let isbn: Option<String> = row.get(5)?;
            let scan = |part: &str| {
                let isbn = isbn
                    .as_deref()
                    .filter(|s| s.len() == 13 && s.bytes().all(|b| b.is_ascii_digit()))?;
                Some(
                    root.join("manga-spine-scans")
                        .join(format!("{isbn}-{part}.jpg")),
                )
            };
            let cover = volume_cover_path(&conn, &root, &id, &art, &relative, &mime);
            Ok((
                id,
                Volume {
                    cover,
                    number: row.get::<_, i64>(4)?.to_string(),
                    owned: row.get(8)?,
                    edition: row.get(9)?,
                    side: if row.get(6)? { scan("side") } else { None },
                    back: if row.get(7)? { scan("back") } else { None },
                },
            ))
        })
        .map_err(|_| CATALOG_ERROR)?;
    for record in records {
        let (id, volume) = record.map_err(|_| CATALOG_ERROR)?;
        if let Some(list) = books.get_mut(id.as_str()) {
            list.push(volume);
        }
    }
    Ok(())
}

// Resolve the same approved sources as the viewer. Never use a cached
// preview to bypass a missing, replaced or inaccessible cover.
pub fn preview_stamp(root: &Path, work: &Work, index: usize) -> Option<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut stamp = DefaultHasher::new();
    let mut add = |path: &Path| -> Option<()> {
        let meta = checked_file(path).ok()?.metadata().ok()?;
        path.hash(&mut stamp);
        meta.len().hash(&mut stamp);
        meta.modified().ok()?.hash(&mut stamp);
        Some(())
    };
    if let Some(book) = work.volumes.get(index) {
        add(book.cover.as_deref()?)?;
        if let Some(side) = book.side.as_deref() {
            add(side)?;
        }
        (book.edition, &book.number).hash(&mut stamp);
    } else {
        if let Some(path) = &work.prints.cover {
            add(path)?;
        } else {
            add(&cover_path(root, &work.id)?)?;
        }
        if work.has_spine && matches!(work.kind.as_str(), "게임" | "AV") {
            add(work.prints.side.as_deref()?)?;
        }
    }
    (
        &work.id,
        &work.kind,
        &work.title,
        &work.owned_platform,
        &work.facts,
    )
        .hash(&mut stamp);
    Some(stamp.finish())
}

pub fn hero_stamp(work: &Work) -> Option<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let path = work.prints.hero.as_deref()?;
    let meta = checked_file(path).ok()?.metadata().ok()?;
    let mut stamp = DefaultHasher::new();
    (path, meta.len(), meta.modified().ok()?).hash(&mut stamp);
    Some(stamp.finish())
}

fn read_artwork(path: &Path) -> Option<Vec<u8>> {
    const MAX_BYTES: u64 = 16 * 1024 * 1024;
    let file = checked_file(path).ok()?;
    if file.metadata().ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    (!bytes.is_empty() && bytes.len() as u64 <= MAX_BYTES).then_some(bytes)
}
