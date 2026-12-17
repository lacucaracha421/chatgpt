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
    pub text: String,
    pub filter: String,
}
#[derive(Clone)]
pub enum Media {
    Catalog(PathBuf, i64, String),
    Local(Option<PathBuf>, String, Option<String>),
    Sample(usize),
}
pub struct Card {
    pub title: String,
    pub subtitle: String,
    pub pages: i32,
    pub meta: String,
    pub marked: bool,
    pub tags: Vec<(String, String)>,
    pub media: Media,
}
pub struct Link {
    pub label: String,
    pub filter: String,
    pub count: i32,
    pub heading: bool,
}
#[derive(Default)]
pub struct Page {
    pub cards: Vec<Card>,
    pub more: bool,
}
const SIZE: usize = 60;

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
            Self::Sample(i) => Some(
                crate::media::PAIRS[(i + page.unwrap_or(0)) % crate::media::PAIRS.len()]
                    .0
                    .to_vec(),
            ),
            Self::Catalog(root, id, url) => manga_picks::cover(root, *id, url).or_else(|| {
                #[cfg(feature = "home-account")]
                if online && !url.is_empty() {
                    return Library::catalog_thumbnail_bytes(url).ok();
                }
                None
            }),
            Self::Local(Some(root), folder, thumb) => {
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

fn tag(namespace: &str, value: &str) -> String {
    format!("{}:{}", namespace, serde_json::to_string(value).unwrap())
}
fn sample(q: &Query, page: u32) -> Page {
    let mut result = Page::default();
    for i in 0..76usize {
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
        if (q.source == 3 && i % 3 != 0)
            || (q.source == 2 && i >= 8)
            || (!q.text.is_empty() && !name.contains(&q.text))
        {
            continue;
        }
        result.cards.push(Card {
            title: name,
            subtitle: "윤여름".into(),
            pages: 24,
            meta: "24쪽".into(),
            marked: i % 3 == 0,
            tags: vec![("윤여름".into(), tag("artist", "summer"))],
            media: Media::Sample(i),
        });
    }
    result.cards = result
        .cards
        .into_iter()
        .skip(page as usize * SIZE)
        .take(SIZE)
        .collect();
    result.more = result.cards.len() == SIZE;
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
fn local(db: &rusqlite::Connection, q: &Query, page: u32) -> rusqlite::Result<Page> {
    #[cfg(windows)]
    let config = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    let root = config
        .and_then(|p| {
            Library::manga_root_on(db, &p.join("com.lakomics.desktop/library-machine.json"))
                .ok()
                .flatten()
        })
        .and_then(|p| local_root(&p).ok());
    let mut statement = db.prepare(
        "SELECT title,coalesce(author,''),page_count,relative_path,thumbnail_relative_path
        FROM manga_series WHERE instr(lower(title||' '||coalesce(author,'')),lower(?1))>0
        ORDER BY modified_at DESC,id LIMIT ?2 OFFSET ?3",
    )?;
    let cards = statement
        .query_map(
            rusqlite::params![q.text, SIZE as i64 + 1, i64::from(page) * SIZE as i64],
            |r| {
                let pages: i32 = r.get(2)?;
                Ok(Card {
                    title: r.get(0)?,
                    subtitle: r.get(1)?,
                    pages,
                    meta: format!("로컬 · {pages}쪽"),
                    marked: false,
                    tags: Vec::new(),
                    media: Media::Local(root.clone(), r.get(3)?, r.get(4)?),
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let more = cards.len() > SIZE;
    Ok(Page {
        cards: cards.into_iter().take(SIZE).collect(),
        more,
    })
}

#[cfg(feature = "home-account")]
fn catalog(
    db: &rusqlite::Transaction<'_>,
    root: &Path,
    q: &Query,
    page: u32,
) -> Result<Page, app_lib::library::error::LibraryError> {
    use app_lib::library::models::{
        CatalogLanguage as Lang, CatalogScope, CatalogSearchQuery, CatalogSort as Sort,
    };
    let text = match (q.filter.is_empty(), q.text.is_empty()) {
        (true, _) => q.text.clone(),
        (_, true) => q.filter.clone(),
        _ => format!("({}) AND {}", q.text, q.filter),
    };
    let query = CatalogSearchQuery {
        provider: Default::default(),
        language: Some(if q.japanese {
            Lang::Japanese
        } else {
            Lang::Korean
        }),
        reveal_blocked: false,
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
    };
    let result = Library::catalog_page_on(db, &query)?;
    let mut out = Page {
        more: result.works.len() == SIZE,
        ..Default::default()
    };
    let mut thumb = db.prepare("SELECT Thumb FROM catalog.Works WHERE Id=?1 AND Expunged=0")?;
    let mut tags=db.prepare("SELECT Namespace,Value FROM catalog.Tags WHERE WorkId=?1 AND Namespace NOT IN ('language','temp') ORDER BY Namespace!='artist',Namespace,Value LIMIT 48")?;
    for grouped in result.works {
        let w = grouped.work;
        let Ok(id) = w.identity.provider_work_id.parse::<i64>() else {
            continue;
        };
        let url = if w.thumbnail_url.is_some() {
            thumb.query_row([id], |r| r.get::<_, String>(0))?
        } else {
            String::new()
        };
        let tags = tags
            .query_map([id], |r| {
                let ns: String = r.get(0)?;
                let value: String = r.get(1)?;
                Ok((value.replace('_', " "), tag(&ns, &value)))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let date = chrono::DateTime::from_timestamp(w.posted, 0)
            .map(|d| d.format("%Y.%m.%d").to_string())
            .unwrap_or_default();
        out.cards.push(Card {
            title: w.title,
            subtitle: w.artists.join(" · "),
            pages: w.file_count as i32,
            meta: format!(
                "{}쪽   ·   조회 {}회   ·   {}   ·   판본 {}",
                w.file_count, w.views, date, grouped.version_count
            ),
            marked: w.bookmarked || grouped.has_bookmarked_version,
            tags,
            media: Media::Catalog(root.to_owned(), id, url),
        });
    }
    Ok(out)
}

#[cfg(feature = "home-account")]
pub fn index(root: &Path) -> Option<Vec<Link>> {
    use app_lib::library::manga_index::MangaFrequentIndex;
    let root = local_root(root).ok()?;
    let translations = bytes(&root.join("catalogs/tag-ko.json"))
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let (db, _guard) = open(&root).ok()?;
    let _catalog = manga_picks::attach(&db, &root.join("catalogs")).ok()?;
    let mut out = Vec::new();
    let mut pins=db.prepare("SELECT namespace,value,label FROM manga_index_pins p WHERE NOT EXISTS(SELECT 1 FROM online_catalog_blocked_tags b WHERE b.namespace=p.namespace AND b.value=p.value) ORDER BY created_at").ok()?;
    for row in pins
        .query_map([], |r| {
            Ok(Link {
                label: r.get(2)?,
                filter: tag(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?),
                count: 0,
                heading: false,
            })
        })
        .ok()?
        .flatten()
    {
        out.push(row);
    }
    let entries = Library::manga_frequent_on(
        &db,
        &translations,
        MangaFrequentIndex {
            bookmark_count: 0,
            tags: vec![],
            artists: vec![],
            tag_limit: 8,
            artist_limit: 5,
        },
    )
    .ok()?;
    for (title, items, limit) in [
        ("자주 보는 태그", entries.tags, 8),
        ("자주 보는 작가", entries.artists, 5),
    ] {
        if items.is_empty() {
            continue;
        }
        out.push(Link {
            label: title.into(),
            filter: String::new(),
            count: 0,
            heading: true,
        });
        for entry in items.into_iter().take(limit) {
            let ident = entry.identity;
            out.push(Link {
                label: ident.label,
                filter: tag(&ident.namespace, &ident.value),
                count: entry.count as i32,
                heading: false,
            });
        }
    }
    Some(out)
}
