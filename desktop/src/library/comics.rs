//! Native manga browser. Keep the catalog transaction read-only, and release
//! both database guards before queuing a single image request.
use super::{checked_file, local_root, manga_picks, open};
#[cfg(feature = "home-account")]
use app_lib::library::Library;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[derive(Clone, PartialEq, Eq)]
pub struct Query {
    pub source: i32,
    pub sort: i32,
    pub japanese: bool,
    pub reveal: bool,
    pub days: Option<u32>,
    pub text: String,
    pub filter: String,
}
#[derive(Clone, PartialEq, Eq)]
pub enum Media {
    Catalog(PathBuf, i64, String),
    Local {
        root: Option<PathBuf>,
        folder: String,
        thumbnail: Option<String>,
        revision: String,
        id: String,
    },
    Somi {
        id: String,
        path: Option<PathBuf>,
        gone: bool,
    },
    Sample(usize),
}
#[derive(Clone)]
pub struct Card {
    pub group: String,
    pub versions: u64,
    pub saved_other: bool,
    pub title: String,
    pub subtitle: String,
    pub pages: i32,
    pub meta: String,
    pub marked: bool,
    pub language: String,
    pub media: Media,
}
#[derive(Default)]
pub struct Link {
    pub namespace: String,
    pub raw: String,
    pub pinned: bool,
    pub extra: bool,
    pub more: bool,
    pub label: String,
    pub filter: String,
    pub count: i32,
    pub heading: bool,
}
#[derive(Default)]
pub struct Page {
    pub cards: Vec<Card>,
    pub total: Option<u64>,
}
pub const SIZE: usize = 60;

fn relative(root: &Path, name: &str) -> Option<PathBuf> {
    if !Path::new(name)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return None;
    }
    let path = root.join(name);
    (path.canonicalize().ok()? == path).then_some(path)
}
fn bytes(path: &Path) -> Option<Vec<u8>> {
    let mut f = checked_file(path).ok()?;
    if f.metadata().ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    let mut data = Vec::new();
    f.read_to_end(&mut data).ok()?;
    Some(data)
}
impl Media {
    pub fn load(&self, page: Option<usize>, online: bool) -> Option<Vec<u8>> {
        match self {
            Self::Somi { path, .. } => bytes(path.as_ref()?),
            Self::Sample(i) => Some(
                crate::media::PAIRS[(i + page.unwrap_or(0)) % crate::media::PAIRS.len()]
                    .0
                    .to_vec(),
            ),
            Self::Catalog(root, id, url) => manga_picks::cover(root, *id, url).or_else(|| {
                #[cfg(feature = "home-account")]
                if online && !url.is_empty() {
                    return Library::native_catalog_cover(root, (*id).try_into().ok()?, url).ok();
                }
                None
            }),
            Self::Local {
                root: Some(root),
                folder,
                thumbnail: thumb,
                ..
            } => {
                if page.is_none() {
                    if let Some(data) = thumb
                        .as_ref()
                        .and_then(|name| {
                            relative(root, ".lakomics-thumbs").and_then(|dir| relative(&dir, name))
                        })
                        .and_then(|p| bytes(&p))
                    {
                        return Some(data);
                    }
                }
                #[cfg(feature = "home-account")]
                {
                    let dir = relative(root, folder)?;
                    let name = Library::manga_page_name(&dir, page.unwrap_or(0)).ok()??;
                    return bytes(&relative(&dir, &name)?);
                }
                #[cfg(not(feature = "home-account"))]
                None
            }
            _ => None,
        }
    }
}

pub fn tag(namespace: &str, value: &str) -> String {
    format!("{}:{}", namespace, serde_json::to_string(value).unwrap())
}
fn sample(q: &Query, page: u32) -> Page {
    let mut result = Page::default();
    let works = if q.source == 1 { 316 } else { 76 };
    for i in 0..works {
        let name = format!(
            "{} {}",
            [
                "한여름의 편지",
                "작은 우체국",
                "바다 건너 숲",
                "별자리 일기"
            ][i % 4],
            i + 1
        );
        if (matches!(q.source, 3 | 4) && i % 3 != 0)
            || (q.source == 2 && i >= 8)
            || (!q.text.is_empty() && !name.contains(&q.text))
        {
            continue;
        }
        result.cards.push(Card {
            group: i.to_string(),
            versions: if matches!(q.source, 0 | 3) { 2 } else { 1 },
            saved_other: false,
            title: name,
            subtitle: "윤여름".into(),
            pages: 24,
            meta: if matches!(q.source, 1 | 4) {
                "조회 421 · 추천 38".into()
            } else {
                "24쪽".into()
            },
            marked: i % 3 == 0,
            language: "한국어".into(),
            media: Media::Sample(i),
        });
    }
    result.total = Some(result.cards.len() as u64);
    result.cards = result
        .cards
        .into_iter()
        .skip(page as usize * SIZE)
        .take(SIZE)
        .collect();
    result
}

pub fn read(
    root: Option<&Path>,
    q: &Query,
    page: u32,
    cancel: Arc<AtomicBool>,
) -> Result<Page, String> {
    let Some(root) = root else {
        return Ok(sample(q, page));
    };
    #[cfg(feature = "home-account")]
    {
        if matches!(q.source, 1 | 4) {
            return board(q, page);
        }
        let root = local_root(root)?;
        let (mut db, _guard) = open(&root)?;
        db.progress_handler(1500, Some(move || cancel.load(Ordering::Relaxed)))
            .map_err(|e| e.to_string())?;
        if q.source == 2 {
            return local(&db, q, page).map_err(|e| e.to_string());
        }
        let _catalog = manga_picks::attach(&db, &root.join("catalogs"))?;
        let tx = db.transaction().map_err(|e| e.to_string())?;
        catalog(&tx, &root, q, page).map_err(|e| e.to_string())
    }
    #[cfg(not(feature = "home-account"))]
    Err("The desktop library feature is required".into())
}

#[cfg(feature = "home-account")]
pub(crate) static MACHINE_FILE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
#[cfg(feature = "home-account")]
pub fn machine_file() -> Option<&'static Path> {
    MACHINE_FILE
        .get_or_init(|| {
            let base = PathBuf::from(std::env::var_os("APPDATA")?);
            base.is_absolute()
                .then(|| base.join("com.lakomics.desktop/library-machine.json"))
        })
        .as_deref()
}

#[cfg(feature = "home-account")]
fn local(db: &rusqlite::Connection, q: &Query, page: u32) -> rusqlite::Result<Page> {
    let root = machine_file()
        .and_then(|p| Library::manga_root_on(db, p).ok().flatten())
        .and_then(|p| local_root(&p).ok());
    let total = db.query_row(
        "SELECT count(*) FROM manga_series WHERE instr(lower(title||' '||coalesce(author,'')),lower(?1))>0",
        [&q.text], |r| r.get::<_, i64>(0),
    )?;
    let mut statement = db.prepare(
        "SELECT title,coalesce(author,''),page_count,relative_path,thumbnail_relative_path,coalesce(cast(modified_at as text),''),id
        FROM manga_series WHERE instr(lower(title||' '||coalesce(author,'')),lower(?1))>0
        ORDER BY modified_at DESC,id LIMIT ?2 OFFSET ?3",
    )?;
    let cards = statement
        .query_map(
            rusqlite::params![q.text, SIZE as i64, i64::from(page) * SIZE as i64],
            |r| {
                let pages: i32 = r.get(2)?;
                Ok(Card {
                    group: String::new(),
                    versions: 1,
                    saved_other: false,
                    title: r.get(0)?,
                    subtitle: r.get(1)?,
                    pages,
                    meta: format!("로컬 · {pages}쪽"),
                    marked: false,
                    language: String::new(),
                    media: Media::Local {
                        root: root.clone(),
                        folder: r.get(3)?,
                        thumbnail: r.get(4)?,
                        revision: r.get(5)?,
                        id: r.get(6)?,
                    },
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Page {
        cards,
        total: Some(total as u64),
    })
}

#[cfg(feature = "home-account")]
fn catalog_query(q: &Query, page: u32) -> app_lib::library::models::CatalogSearchQuery {
    use app_lib::library::models::{
        CatalogLanguage as Lang, CatalogScope, CatalogSearchQuery, CatalogSort as Sort,
    };
    let text = match (q.filter.is_empty(), q.text.is_empty()) {
        (true, _) => q.text.clone(),
        (_, true) => q.filter.clone(),
        _ => format!("({}) AND {}", q.text, q.filter),
    };
    CatalogSearchQuery {
        provider: Default::default(),
        language: Some(if q.japanese {
            Lang::Japanese
        } else {
            Lang::Korean
        }),
        reveal_blocked: q.reveal,
        text,
        sort: match q.sort {
            1 => Sort::HotWeek,
            2 => Sort::HotMonth,
            3 => Sort::Latest,
            4 => Sort::Views,
            5 => Sort::BookmarkAdded,
            _ => Sort::HotDay,
        },
        scope: if q.source == 3 {
            CatalogScope::Bookmarked
        } else {
            CatalogScope::All
        },
        page,
        page_size: SIZE as u32,
    }
}

#[cfg(feature = "home-account")]
pub fn catalog_total(root: &Path, q: &Query, cancel: Arc<AtomicBool>) -> Option<u64> {
    let root = local_root(root).ok()?;
    let (mut db, _guard) = open(&root).ok()?;
    db.progress_handler(1500, Some(move || cancel.load(Ordering::Relaxed)))
        .ok()?;
    let _catalog = manga_picks::attach(&db, &root.join("catalogs")).ok()?;
    let tx = db.transaction().ok()?;
    Library::catalog_total_on(&tx, &catalog_query(q, 0)).ok()?
}

#[cfg(feature = "home-account")]
fn catalog(
    db: &rusqlite::Transaction<'_>,
    root: &Path,
    q: &Query,
    page: u32,
) -> Result<Page, app_lib::library::error::LibraryError> {
    let result = Library::catalog_page_on(db, &catalog_query(q, page))?;
    let mut out = Page::default();
    for grouped in result.works {
        out.cards.push(entry(
            db,
            root,
            grouped.work,
            grouped.group_id,
            grouped.version_count,
            grouped.has_bookmarked_version,
        )?);
    }
    Ok(out)
}

#[cfg(feature = "home-account")]
fn entry(
    db: &rusqlite::Connection,
    root: &Path,
    w: app_lib::library::models::CatalogWork,
    group: String,
    versions: u64,
    saved_other: bool,
) -> rusqlite::Result<Card> {
    let mut thumb = db.prepare("SELECT Thumb FROM catalog.Works WHERE Id=?1 AND Expunged=0")?;
    let id = w
        .identity
        .provider_work_id
        .parse::<i64>()
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    let url = if w.thumbnail_url.is_some() {
        thumb.query_row([id], |r| r.get::<_, String>(0))?
    } else {
        String::new()
    };
    let date = chrono::DateTime::from_timestamp(w.posted, 0)
        .map(|d| d.format("%Y.%m.%d").to_string())
        .unwrap_or_default();
    Ok(Card {
        group,
        versions,
        saved_other,
        title: w.title,
        subtitle: w.artists.join(" · "),
        pages: w.file_count as i32,
        meta: format!(
            "{}쪽   ·   조회 {}회   ·   {}   ·   판본 {}",
            w.file_count, w.views, date, versions
        ),
        marked: w.bookmarked,
        language: String::new(),
        media: Media::Catalog(root.to_owned(), id, url),
    })
}

pub type Labels = std::sync::OnceLock<std::collections::BTreeMap<String, String>>;

#[cfg(feature = "home-account")]
fn labels_for<'a>(
    root: &Path,
    labels: &'a Labels,
) -> &'a std::collections::BTreeMap<String, String> {
    labels.get_or_init(|| {
        bytes(&root.join("catalogs/tag-ko.json"))
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    })
}

#[cfg(feature = "home-account")]
pub fn detail(
    root: &Path,
    id: i64,
    labels: &Labels,
) -> Option<app_lib::library::models::CatalogWorkDetail> {
    let root = local_root(root).ok()?;
    let translations = labels_for(&root, labels);
    let (db, _guard) = open(&root).ok()?;
    let _catalog = manga_picks::attach(&db, &root.join("catalogs")).ok()?;
    Library::catalog_detail_on(&db, id.try_into().ok()?, Some(translations)).ok()
}

pub fn language(name: &str) -> &str {
    match name {
        "korean" => "한국어",
        "japanese" => "일본어",
        "english" => "영어",
        "chinese" => "중국어",
        "translated" => "번역",
        "rewrite" => "재작성",
        "textless" => "대사 없음",
        _ => name,
    }
}

#[cfg(feature = "home-account")]
pub fn index(root: &Path, labels: &Labels) -> Option<Vec<Link>> {
    use app_lib::library::manga_index::MangaFrequentIndex;
    let root = local_root(root).ok()?;
    let translations = labels_for(&root, labels);
    let (db, _guard) = open(&root).ok()?;
    let _catalog = manga_picks::attach(&db, &root.join("catalogs")).ok()?;
    let mut out = Vec::new();
    let mut pins=db.prepare("SELECT namespace,value,label FROM manga_index_pins p WHERE NOT EXISTS(SELECT 1 FROM online_catalog_blocked_tags b WHERE b.namespace=p.namespace AND b.value=p.value) ORDER BY created_at").ok()?;
    for row in pins
        .query_map([], |r| {
            Ok(Link {
                namespace: r.get(0)?,
                raw: r.get(1)?,
                pinned: true,
                label: r.get(2)?,
                filter: tag(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?),
                count: 0,
                heading: false,
                ..Default::default()
            })
        })
        .ok()?
        .flatten()
    {
        out.push(row);
    }
    let entries = Library::manga_frequent_on(
        &db,
        translations,
        MangaFrequentIndex {
            bookmark_count: 0,
            tags: vec![],
            artists: vec![],
            tag_limit: 8,
            artist_limit: 5,
        },
    )
    .ok()?;
    if !out.is_empty() {
        out.insert(
            0,
            Link {
                label: "고정".into(),
                filter: String::new(),
                count: 0,
                heading: true,
                ..Default::default()
            },
        );
    }
    for (title, items, limit) in [
        ("자주 찾는 태그", entries.tags, 8),
        ("작가", entries.artists, 5),
    ] {
        let items: Vec<_> = items
            .into_iter()
            .filter(|item| {
                let key = tag(&item.identity.namespace, &item.identity.value);
                if let Some(pin) = out.iter_mut().find(|p| p.filter == key) {
                    pin.count = item.count as i32;
                    return false;
                }
                true
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        out.push(Link {
            label: title.into(),
            filter: String::new(),
            count: 0,
            heading: true,
            ..Default::default()
        });
        let count = items.len();
        let artists = items[0].identity.namespace == "artist";
        for (i, entry) in items.into_iter().enumerate() {
            let ident = entry.identity;
            out.push(Link {
                label: ident.label,
                filter: tag(&ident.namespace, &ident.value),
                namespace: ident.namespace,
                raw: ident.value,
                extra: i >= limit,
                count: entry.count as i32,
                heading: false,
                ..Default::default()
            });
        }
        if count > limit {
            out.push(Link {
                more: true,
                namespace: if artists { "artist" } else { "tag" }.into(),
                count: count as i32,
                ..Default::default()
            });
        }
    }
    Some(out)
}

pub fn editions(
    root: Option<&Path>,
    card: &Card,
    japanese: bool,
    reveal: bool,
) -> Option<(Vec<Card>, Option<String>)> {
    let Some(root) = root else {
        let mut second = card.clone();
        second.title.push_str(" · 2판");
        second.media = Media::Sample(1);
        second.marked = false;
        second.language = "일본어".into();
        return Some((vec![card.clone(), second], None));
    };
    #[cfg(feature = "home-account")]
    {
        use app_lib::library::models::{CatalogGroupEditionsQuery, CatalogLanguage};
        let root = local_root(root).ok()?;
        let (mut db, _guards) = open(&root).ok()?;
        let _catalog = manga_picks::attach(&db, &root.join("catalogs")).ok()?;
        let tx = db.transaction().ok()?;
        let mut query = CatalogGroupEditionsQuery {
            provider: Default::default(),
            group_id: card.group.clone(),
            language: Some(if japanese {
                CatalogLanguage::Japanese
            } else {
                CatalogLanguage::Korean
            }),
            reveal_blocked: reveal,
            page: 0,
            page_size: 100,
        };
        let mut out = Vec::new();
        let mut preferred;
        loop {
            let page = Library::catalog_editions_on(&tx, &query).ok()?;
            preferred = page.selected_provider_work_id;
            if page.works.is_empty() {
                break;
            }
            for work in page.works {
                out.push(
                    entry(
                        &tx,
                        &root,
                        work,
                        card.group.clone(),
                        page.total_count,
                        false,
                    )
                    .ok()?,
                );
            }
            if out.len() as u64 >= page.total_count {
                break;
            }
            query.page += 1;
        }
        let any = out.iter().any(|c| c.marked);
        let mut languages=tx.prepare("SELECT Value FROM catalog.Tags WHERE WorkId=?1 AND Namespace='language' ORDER BY Value").ok()?;
        for c in &mut out {
            c.saved_other = any && !c.marked;
            if let Media::Catalog(_, id, _) = &c.media {
                c.language = languages
                    .query_map([id], |row| row.get::<_, String>(0))
                    .ok()?
                    .flatten()
                    .find(|name| !matches!(name.as_str(), "translated" | "rewrite"))
                    .map(|value| language(&value).to_owned())
                    .unwrap_or_default();
            }
        }
        return Some((out, preferred));
    }
    #[cfg(not(feature = "home-account"))]
    None
}

#[cfg(feature = "home-account")]
fn board(q: &Query, page: u32) -> Result<Page, String> {
    #[cfg(windows)]
    let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".local/share")));
    let dir = dir
        .ok_or("SOMI_LOGIN_REQUIRED")?
        .join("com.lakomics.desktop/somi");
    if !dir.join("somi.db").is_file() {
        return Err("SOMI_LOGIN_REQUIRED".into());
    }
    let root = local_root(&dir)?;
    let (db, _guards) = super::open_database(&root.join("somi.db"))?;
    let sort = match q.sort {
        0 => "votes",
        1 => "comments",
        2 => "old",
        4 => "views",
        5 => "added",
        _ => "new",
    };
    let (rows, total) = Library::somi_snapshot(
        db,
        &q.text,
        sort,
        page.saturating_mul(SIZE as u32),
        q.days,
        q.source == 4,
    )?;
    let cards = rows
        .into_iter()
        .map(|post| {
            let path = post.cover.map(|key| {
                let folder = root.join("thumbs").join(&key[..2]);
                ["webp", "jpg"]
                    .into_iter()
                    .map(|ext| folder.join(format!("{key}.{ext}")))
                    .find(|p| p.is_file())
                    .unwrap_or_else(|| folder.join(format!("{key}.webp")))
            });
            Card {
                title: if post.gone {
                    format!("× {}", post.title)
                } else {
                    post.title
                },
                subtitle: post.writer,
                pages: post.pages.unwrap_or(0) as i32,
                meta: if post.gone {
                    "삭제됨".into()
                } else {
                    format!("조회 {} · 추천 {}", post.views, post.votes)
                },
                group: String::new(),
                versions: 1,
                saved_other: false,
                marked: post.bookmarked,
                language: String::new(),
                media: Media::Somi {
                    id: post.id,
                    path,
                    gone: post.gone,
                },
            }
        })
        .collect();
    Ok(Page {
        cards,
        total: Some(total.max(0) as u64),
    })
}

#[derive(Default)]
pub struct Reader {
    #[cfg(feature = "home-account")]
    remote: std::sync::Mutex<Option<Arc<app_lib::library::native_manga::Reader>>>,
}
impl Reader {
    pub fn page(
        &self,
        media: &Media,
        index: usize,
        online: bool,
        foreground: bool,
    ) -> Option<(Vec<u8>, Option<usize>)> {
        #[cfg(feature = "home-account")]
        if let Media::Catalog(root, id, _) = media {
            let id = u64::try_from(*id).ok()?;
            let cache = root.join("cache/remote-manga");
            if let Some(data) = bytes(&cache.join(format!("pages/{id}/{}.bin", index + 1))) {
                return Some((data, None));
            }
            if !online {
                return None;
            }
            let mut remote = self.remote.lock().ok()?;
            if remote.is_none() {
                let base: Option<String> = {
                    let (db, _guards) = open(root).ok()?;
                    db.query_row(
                        "SELECT cloud_api_base_url FROM library_settings WHERE singleton=1",
                        [],
                        |r| r.get(0),
                    )
                    .ok()?
                };
                let cached = bytes(&cache.join(format!("manifests/khentai-{id}.json")));
                *remote = Some(Arc::new(
                    app_lib::library::native_manga::Reader::resolve(
                        id,
                        cached.as_deref(),
                        base.as_deref(),
                    )
                    .ok()?,
                ));
            }
            // Resolve once, then let the first page and its neighbors overlap.
            let reader = remote.as_ref()?.clone();
            drop(remote);
            let Ok(bytes) = reader.page(index) else {
                if foreground {
                    let mut current = self.remote.lock().ok()?;
                    if current.as_ref().is_some_and(|r| Arc::ptr_eq(r, &reader)) {
                        *current = None;
                    }
                }
                return None;
            };
            return Some((bytes, reader.count()));
        }
        if matches!(media, Media::Local { .. } | Media::Sample(_)) {
            return Some((media.load(Some(index), false)?, None));
        }
        None
    }
}

#[derive(Default)]
pub struct Suggestions {
    #[cfg(feature = "home-account")]
    lookup: Option<app_lib::library::CatalogLookupCache>,
}
impl Suggestions {
    pub fn search(&mut self, root: Option<&Path>, text: &str) -> Vec<Link> {
        let Some(root) = root else {
            return vec![Link {
                label: "별자리 일기".into(),
                filter: "별자리".into(),
                count: 19,
                heading: false,
                ..Default::default()
            }];
        };
        #[cfg(feature = "home-account")]
        {
            if self.lookup.is_none() {
                self.lookup = local_root(root).ok().and_then(|root| {
                    let dir = root.join("catalogs");
                    app_lib::library::CatalogLookupCache::from_files(
                        &bytes(&dir.join("suggestions.json"))?,
                        &bytes(&dir.join("tag-ko.json"))?,
                    )
                });
            }
            if let Some(lookup) = self.lookup.as_ref() {
                return lookup
                    .suggest(text, 10)
                    .into_iter()
                    .map(|entry| {
                        let filter = entry
                            .value
                            .split_once(':')
                            .map(|(ns, value)| tag(ns, value))
                            .unwrap_or(entry.value);
                        Link {
                            label: entry.label,
                            filter,
                            count: entry.count as i32,
                            heading: false,
                            ..Default::default()
                        }
                    })
                    .collect();
            }
        }
        Vec::new()
    }
}
