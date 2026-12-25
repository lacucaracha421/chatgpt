//! Find takes a fresh directory snapshot on each open. Only opaque destination
//! identifiers survive a session, never queries, note titles or other result text.
mod series;

use super::{layout::Images, library, loader, places, related, MatchRow, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

/// Positions of the names that contain the typed text or initials, ignoring case and spaces.
pub(crate) fn name_hits(names: impl Iterator<Item = slint::SharedString>, query: &str) -> Vec<i32> {
    let plain = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let query = plain(query);
    names
        .enumerate()
        .filter(|(_, name)| {
            let name = plain(name);
            name.contains(&query) || initials(&name).contains(&query)
        })
        .map(|(i, _)| i as i32)
        .collect()
}

#[derive(Default)]
struct Target {
    kind: i32,
    id: String,
    name: String,
    detail: String,
    aliases: Vec<String>,
    count: i32,
    pictures: Option<Images>,
    series: Option<series::Link>,
}

fn directory(root: Option<&std::path::Path>, safe_only: bool) -> Result<Vec<Target>, String> {
    let mut entries = Vec::new();
    for (area, kind) in [(1, 3), (2, 4)] {
        let groups = match root {
            Some(path) => places::catalog(path, area, safe_only)?,
            None => places::samples(area, safe_only),
        };
        for item in groups {
            let g = item.group;
            let label = if area == 1 { "작가" } else { "앨범" };
            entries.push(Target {
                kind,
                id: g.id,
                name: g.name,
                aliases: g.aliases,
                count: g.count,
                detail: if g.subtitle.is_empty() {
                    format!("{label} · 에셋 {}장", g.count)
                } else {
                    format!("{label} · {}", g.subtitle)
                },
                pictures: Some(item.pictures),
                ..Default::default()
            });
        }
    }
    let (dates, today) = match root {
        Some(path) => (
            library::saved_days(path)?,
            chrono::Local::now().date_naive(),
        ),
        None => (
            super::home::sample_counts(),
            super::calendar::sample_date(0),
        ),
    };
    for (date, count) in dates.range(..=today).rev() {
        entries.push(Target {
            kind: 7,
            id: date.to_string(),
            name: date.format("%Y년 %-m월 %-d일").to_string(),
            detail: format!("저장일 · {date} · {}", super::calendar::weekday(*date)),
            count: *count,
            ..Default::default()
        });
    }
    if let Ok(works) = super::works::catalog(root) {
        for w in works {
            entries.push(Target {
                kind: 9,
                id: w.id,
                name: w.title,
                detail: format!("컬렉션 · {}  {}", w.kind, w.subtitle),
                count: -1,
                ..Default::default()
            });
        }
    }
    // A library without release data can still be searched for images and dates.
    if let Ok(schedule) = super::releases::Schedule::load(root) {
        for r in schedule.into_entries().into_iter().rev() {
            entries.push(Target {
                kind: 8,
                id: r.date.to_string(),
                name: format!("{} {}", r.title, r.detail).trim_end().to_owned(),
                detail: format!("발매 · {} · {} · {}", r.date, r.kind, r.source),
                count: -1,
                ..Default::default()
            });
        }
    }
    Ok(entries)
}

fn tag_entries(root: Option<&std::path::Path>, safe_only: bool) -> Result<Vec<Target>, String> {
    let row = |id: String, name: String, count| Target {
        kind: 6,
        detail: format!("태그 · {}", id.replace('_', " ")),
        id,
        name,
        count,
        ..Default::default()
    };
    if let Some(path) = root {
        Ok(library::vocabulary(path, safe_only)?
            .into_iter()
            .map(|(tag, total)| row(tag.key, tag.label, total))
            .collect())
    } else {
        Ok(std::iter::once(("landscape", "풍경"))
            .chain((0..4).map(related::scene))
            .map(|(key, label)| {
                row(
                    key.into(),
                    label.into(),
                    (0..1008)
                        .filter(|&id| related::sample_matches(id, key))
                        .count() as i32,
                )
            })
            .collect())
    }
}

pub(crate) fn initials(text: &str) -> String {
    const INITIALS: [char; 19] = [
        'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ',
        'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
    ];
    text.chars()
        .map(|c| {
            if ('가'..='힣').contains(&c) {
                INITIALS[(c as usize - 0xac00) / 588]
            } else {
                c
            }
        })
        .collect()
}

fn compact(tag: &str) -> String {
    tag.chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn text_rank(text: &str, key: &str) -> Option<i32> {
    if text == key {
        Some(0)
    } else if text.starts_with(key) {
        Some(1)
    } else if text.contains(key) {
        Some(2)
    } else if key.chars().any(|c| ('ㄱ'..='ㅎ').contains(&c)) && initials(text).contains(key) {
        Some(3)
    } else {
        None
    }
}

impl Target {
    // A raw creator key can be a handle. Keep it and the library path out of the view file.
    fn recent_id(&self) -> Option<String> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if !matches!(self.kind, 2..=4 | 7 | 9 | 10) {
            return None;
        }
        let mut h = DefaultHasher::new();
        (self.kind, &self.id, self.series.as_ref().map(|s| &s.filter)).hash(&mut h);
        Some(format!("{:016x}", h.finish()))
    }

    fn rank(&self, key: &str, words: &[String]) -> Option<(i32, Option<&str>)> {
        if key.is_empty() {
            return None;
        }
        let name = compact(&self.name);
        let raw = matches!(self.kind, 6 | 7).then(|| compact(&self.id));
        let primary = |word: &str| {
            text_rank(&name, word)
                .into_iter()
                .chain(raw.as_deref().and_then(|s| text_rank(s, word)))
                .min()
        };
        let alternate = |word: &str| {
            let word = word.trim_start_matches('@');
            if word.is_empty() {
                return None;
            }
            self.aliases
                .iter()
                .filter_map(|alias| {
                    text_rank(compact(alias).trim_start_matches('@'), word)
                        .map(|rank| (rank, alias.as_str()))
                })
                .min()
        };
        if let Some(rank) = primary(key) {
            return Some((rank, None));
        }
        if let Some((rank, alias)) = alternate(key) {
            return Some((rank, Some(alias)));
        }
        // Each word can qualify a different field, including an artist's original name.
        let detail = (self.kind != 6).then(|| compact(&self.detail));
        let mut matched = None;
        for word in words {
            if primary(word).is_some() {
                continue;
            }
            if let Some((_, alias)) = alternate(word) {
                matched = Some(alias);
            } else if !detail
                .as_deref()
                .is_some_and(|s| text_rank(s, word).is_some())
            {
                return None;
            }
        }
        Some((4, matched))
    }
}

const RECENT_LIMIT: usize = 5;
pub(crate) const SAVED_LIMIT: usize = 40;

fn remember(app: &Trial, id: &str) {
    let prefix = super::window_state::library_key(app);
    let key = format!("{prefix}{id}");
    let mut count = 1;
    let mut keys = vec![slint::SharedString::from(key.as_str())];
    for previous in app.get_recent_destinations().iter() {
        if previous.as_str() == key || keys.len() >= SAVED_LIMIT {
            continue;
        }
        if previous.starts_with(&prefix) {
            if count >= RECENT_LIMIT {
                continue;
            }
            count += 1;
        }
        keys.push(previous);
    }
    app.set_recent_destinations(ModelRc::new(VecModel::from(keys)));
}

#[derive(Default)]
struct Search {
    root: Option<PathBuf>,
    recent: Vec<usize>,
    entries: Vec<Target>,
    query: String,
    scope: i32,
    results: Vec<usize>,
    generation: Arc<AtomicUsize>,
}

impl Search {
    fn preview(&self, app: &Trial, version: usize) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let Some(row) = app.get_find_rows().row_data(0) else {
            return;
        };
        if !matches!(row.kind, 1 | 6 | 7) || (row.kind == 7 && self.scope != 0) {
            return;
        }
        let range = app.get_find_range();
        let id = self
            .results
            .first()
            .map(|&i| self.entries[i].id.clone())
            .unwrap_or_default();
        let text = match row.kind {
            7 => format!("저장일 {id}"),
            6 => app.get_query().to_string(),
            _ => self.query.trim().to_owned(),
        };
        let mut q =
            crate::gallery::current_query(app, &text, app.get_favorite(), app.get_oldest(), 0);
        let mut global = library::Query {
            safe_only: q.safe_only,
            ..Default::default()
        };
        if row.kind == 6 {
            q.tags.retain(|(key, _)| key != &id);
            q.tags.push((id.clone(), false));
            global.tags.push((id, false));
        } else {
            global.rated = q.rated.clone();
            global.search = q.search.clone();
        }
        let local = range == 1 || (range == 0 && (row.kind != 1 || q.rated.is_some()));
        app.set_find_previewing(local && range == 0);
        let generation = self.generation.clone();
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(105), move || {
            if generation.load(Ordering::Relaxed) != version {
                return;
            }
            std::thread::spawn(move || {
                let result = library::preview_matches(&root, if local { &q } else { &global })
                    .and_then(|page| {
                        if local && range == 0 && page.items.is_empty() {
                            library::preview_matches(&root, &global).map(|all| (all, true))
                        } else {
                            Ok((page, false))
                        }
                    });
                let Ok((page, fallback)) = result else {
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        if generation.load(Ordering::Relaxed) == version {
                            app.set_find_previewing(false);
                        }
                    });
                    return;
                };
                let count = page.matching.unwrap_or(page.items.len() as i32);
                let images = Images::catalog(page.items);
                let mut previews = vec![];
                for i in 0..count.clamp(0, 7) as usize {
                    if generation.load(Ordering::Relaxed) != version {
                        return;
                    }
                    if let Ok(rgb) = loader::decode(None, &images, i, false) {
                        previews.push(rgb);
                    }
                }
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if !app.get_find_open()
                        || app.get_private_mode()
                        || app.get_safe_only() != q.safe_only
                        || generation.load(Ordering::Relaxed) != version
                    {
                        return;
                    }
                    let rows = app.get_find_rows();
                    if let Some(mut item) = rows.row_data(0) {
                        item.count = count;
                        item.detail = if fallback {
                            "현재 위치에 없음 · 전체 에셋에서 보기"
                        } else if local {
                            "현재 위치에서 보기"
                        } else {
                            "전체 에셋에서 보기"
                        }
                        .into();
                        if fallback {
                            if item.kind == 1 {
                                item.name = "전체 에셋에서 검색".into();
                            }
                            app.set_find_fallback(0);
                        }
                        rows.set_row_data(0, item);
                        app.set_find_previewing(false);
                        app.set_find_previews(ModelRc::new(VecModel::from(
                            previews
                                .into_iter()
                                .map(Image::from_rgb8)
                                .collect::<Vec<_>>(),
                        )));
                    }
                });
            });
        });
    }
    fn refresh(&mut self, app: &Trial, fixture: Option<PathBuf>) {
        let version = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let typed = self.query.trim();
        let key = typed.to_lowercase();
        let tag_key = compact(typed);
        let words: Vec<_> = key
            .split_whitespace()
            .map(compact)
            .filter(|s| !s.is_empty())
            .collect();
        let assets = !app.get_home_open() && !app.get_comics_open() && !app.get_works_open();
        let local = assets && app.get_find_range() == 1;
        let mut ranks = Vec::new();
        for (index, row) in self.entries.iter().enumerate() {
            if self.scope != 0 && self.scope != row.kind {
                continue;
            }
            if local && !matches!(row.kind, 6 | 7) {
                continue;
            }
            if key.is_empty() {
                if let Some(position) = self
                    .recent
                    .iter()
                    .position(|i| *i == index)
                    .filter(|_| !assets)
                {
                    ranks.push((position as i32, index));
                } else if self.scope != 0 || row.kind == 5 {
                    ranks.push((RECENT_LIMIT as i32, index));
                }
                continue;
            }
            if let Some(link) = &row.series {
                if let Some(mut rank) = link.rank(&tag_key, &words).or_else(|| {
                    row.aliases
                        .iter()
                        .any(|a| words.iter().all(|w| a.contains(w)))
                        .then_some(7)
                }) {
                    // In Assets prefer a character to its identically named linked folder.
                    if assets && rank == 0 && link.kind == library::PlaceKind::Character {
                        rank = -1;
                    }
                    ranks.push((rank, index));
                }
                continue;
            }
            if let Some((rank, _)) = row.rank(&tag_key, &words) {
                ranks.push((rank, index));
            }
        }
        ranks.sort_unstable();
        let mut tag_count = 0;
        let mut extras_count = 0;
        self.results = ranks
            .into_iter()
            .filter(|&(_, index)| {
                if self.scope == 0 && self.entries[index].kind == 6 {
                    tag_count += 1;
                    return tag_count <= 6;
                }
                if self.scope == 0
                    && self.entries[index]
                        .series
                        .as_ref()
                        .is_some_and(series::Link::extras)
                {
                    extras_count += 1;
                    return extras_count <= 6;
                }
                true
            })
            .take(15)
            .map(|(_, index)| index)
            .collect();
        let mut jobs = Vec::new();
        let mut rows = Vec::new();
        for &index in &self.results {
            let row = &self.entries[index];
            if let Some(source) = row.pictures.clone() {
                jobs.push((rows.len(), source));
            }
            rows.push(MatchRow {
                name: row.name.as_str().into(),
                detail: if assets
                    && app.get_find_range() != 2
                    && (row.kind == 6 || (row.kind == 7 && self.scope == 0))
                {
                    format!("현재 위치에서 필터링 · {}", row.detail).into()
                } else if !assets && key.is_empty() && self.recent.contains(&index) {
                    format!("최근 · {}", row.detail).into()
                } else {
                    match row
                        .rank(&tag_key, &words)
                        .and_then(|(_, alias)| alias)
                        .filter(|_| row.series.is_none())
                    {
                        Some(alias) => format!("작가 · {alias}").into(),
                        None => row.detail.as_str().into(),
                    }
                },
                count: if assets && app.get_find_range() != 2 && matches!(row.kind, 6 | 7) {
                    -1
                } else {
                    row.count
                },
                kind: row.kind,
                character: row
                    .series
                    .as_ref()
                    .is_some_and(|s| s.kind == library::PlaceKind::Character),
                cover: Default::default(),
            });
        }
        if self.scope == 1 || (self.scope == 0 && !typed.is_empty()) {
            rows.push(MatchRow {
                name: if typed.is_empty() {
                    "모든 에셋 보기".into()
                } else {
                    format!(
                        "{}에서 ‘{typed}’ 검색",
                        if local
                            || (assets
                                && app.get_find_range() == 0
                                && crate::inspect::minimum(typed).is_some())
                        {
                            "현재 위치"
                        } else {
                            "모든 에셋"
                        }
                    )
                    .into()
                },
                detail: "제목 · 파일명 · 작가".into(),
                count: -1,
                kind: 1,
                character: false,
                cover: Default::default(),
            });
        }
        app.set_find_previewing(false);
        app.set_find_previews(Default::default());
        app.set_find_fallback(-1);
        app.set_find_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        if assets && !key.is_empty() {
            self.preview(app, version);
        }
        if jobs.is_empty() {
            return;
        }
        let weak = app.as_weak();
        let generation = self.generation.clone();
        // Don't start a decoding thread for every composition update.
        slint::Timer::single_shot(std::time::Duration::from_millis(80), move || {
            if generation.load(Ordering::Relaxed) != version {
                return;
            }
            std::thread::spawn(move || {
                for (i, pictures) in jobs {
                    if generation.load(Ordering::Relaxed) != version {
                        break;
                    }
                    let Ok(rgb) = loader::decode(fixture.as_deref(), &pictures, 0, false) else {
                        continue;
                    };
                    let active = generation.clone();
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        if !app.get_find_open()
                            || app.get_private_mode()
                            || active.load(Ordering::Relaxed) != version
                        {
                            return;
                        }
                        let rows = app.get_find_rows();
                        if let Some(mut row) = rows.row_data(i) {
                            row.cover = Image::from_rgb8(rgb);
                            rows.set_row_data(i, row);
                        }
                    });
                }
            });
        });
    }
}

pub fn attach(app: &Trial, root: Option<PathBuf>, fixture: Option<PathBuf>) {
    let state = Rc::new(RefCell::new(Search::default()));
    let weak = app.as_weak();
    let current = state.clone();
    let directory_fixture = fixture.clone();
    app.on_prepare_find(move |open| {
        let app = weak.unwrap();
        let generation = {
            let mut search = current.borrow_mut();
            search.generation.fetch_add(1, Ordering::Relaxed);
            *search = Search::default();
            search.root = root.clone();
            search.generation.clone()
        };
        app.set_find_previews(Default::default());
        app.set_find_previewing(false);
        app.set_find_rows(Default::default());
        app.set_find_failed(false);
        app.set_find_loading(open);
        if !open {
            return;
        }
        let root = root.clone();
        let weak = app.as_weak();
        let current = current.clone();
        let fixture = directory_fixture.clone();
        let safe_only = app.get_safe_only();
        let paths = series::paths(&app);
        let current_series = app.get_series_id().to_string();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            // Independent projections use read-only connections. Discard
            // the entire snapshot on close so an edited tag is fresh on reopen.
            let result = std::thread::scope(|scope| {
                let vocabulary = scope.spawn(|| tag_entries(root.as_deref(), safe_only));
                let mut entries = directory(root.as_deref(), safe_only)?;
                if let Some(root) = root.as_deref().filter(|_| !paths.is_empty()) {
                    // An older catalog without group support can still search ordinary folders.
                    if let Ok(places) = library::series_places(root, safe_only) {
                        let mut people = series::targets(&paths, &places, &current_series);
                        if let Ok(data) = library::overview_people(root, "", safe_only) {
                            let mut art: std::collections::HashMap<_, _> = data
                                .entries
                                .into_iter()
                                .map(|p| (p.id.clone(), p))
                                .collect();
                            for row in &mut people {
                                let Some(id) = row
                                    .series
                                    .as_ref()
                                    .and_then(|l| l.filter.strip_prefix("target:"))
                                else {
                                    continue;
                                };
                                if let Some(p) = art.remove(id) {
                                    row.aliases.push(compact(&format!(
                                        "{} {} {}",
                                        p.name, p.appearance, p.description
                                    )));
                                    row.count = p.count;
                                    if !p.covers.is_empty() {
                                        row.pictures = Some(Images::catalog(p.covers));
                                    }
                                }
                            }
                        }
                        entries.extend(people);
                    }
                }
                entries.extend(vocabulary.join().map_err(|_| String::new())??);
                Ok::<_, String>(entries)
            });
            let _ = tx.send(result);
        });
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or_else(|_| Err(String::new()));
            let Some(app) = weak.upgrade() else {
                return;
            };
            if !app.get_find_open()
                || app.get_private_mode()
                || app.get_safe_only() != safe_only
                || !Arc::ptr_eq(&generation, &current.borrow().generation)
            {
                return;
            }
            let mut entries = Vec::new();
            for (id, name) in [
                ("0", "모든 에셋"),
                ("1", "작가"),
                ("2", "앨범"),
                ("3", "정리함"),
                ("likes", "좋아요"),
                ("home", "홈 달력"),
                ("works", "컬렉션"),
                ("comics", "망가"),
                ("similarity", "유사 이미지 검토"),
                ("trash", "휴지통"),
                ("settings", "설정"),
            ] {
                if !app.get_library() && matches!(id, "trash" | "similarity" | "settings") {
                    continue;
                }
                entries.push(Target {
                    kind: 5,
                    id: id.into(),
                    name: name.into(),
                    detail: "메뉴".into(),
                    count: -1,
                    ..Default::default()
                });
            }
            for folder in app.get_folders().iter() {
                entries.push(Target {
                    kind: 2,
                    id: folder.id.to_string(),
                    name: folder.name.to_string(),
                    detail: if folder.series { "시리즈" } else { "폴더" }.into(),
                    count: folder.count,
                    ..Default::default()
                });
            }
            match result {
                Ok(groups) => entries.extend(groups),
                Err(_) => app.set_find_failed(true),
            }
            for note in app.global::<crate::Board>().invoke_find_titles().iter() {
                entries.push(Target {
                    kind: 10,
                    id: note.id.to_string(),
                    name: note.name.to_string(),
                    detail: "메모".into(),
                    count: -1,
                    ..Default::default()
                });
            }
            let prefix = super::window_state::library_key(&app);
            let ids = app
                .get_recent_destinations()
                .iter()
                .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
                .take(RECENT_LIMIT)
                .collect::<Vec<_>>();
            let mut search = current.borrow_mut();
            if !ids.is_empty() {
                let mut resolved = vec![None; ids.len()];
                for (i, row) in entries.iter().enumerate() {
                    if let Some(rank) = row
                        .recent_id()
                        .and_then(|key| ids.iter().position(|id| *id == key))
                    {
                        resolved[rank] = Some(i);
                    }
                }
                search.recent = resolved.into_iter().flatten().collect();
            }
            search.entries = entries;
            search.refresh(&app, fixture);
            drop(search);
            app.set_find_loading(false);
        })
        .unwrap();
    });
    let weak = app.as_weak();
    let filter = state.clone();
    app.on_find(move |query, scope| {
        let app = weak.unwrap();
        if !app.get_find_open() || app.get_private_mode() {
            return;
        }
        let mut search = filter.borrow_mut();
        search.query = query.into();
        search.scope = scope;
        if !app.get_find_loading() {
            search.refresh(&app, fixture.clone());
        }
    });
    let weak = app.as_weak();
    app.on_accept_find(move |index, excluded| {
        let app = weak.unwrap();
        if !app.get_find_open() || app.get_private_mode() || app.get_find_loading() {
            return;
        }
        let Some(row) = app.get_find_rows().row_data(index as usize) else {
            return;
        };
        let (id, filter, recent) = {
            let search = state.borrow();
            if row.kind == 1 {
                (search.query.trim().to_owned(), None, None)
            } else {
                let target = &search.entries[search.results[index as usize]];
                (
                    target.id.clone(),
                    target.series.as_ref().map(|link| link.filter.clone()),
                    target.recent_id(),
                )
            }
        };
        let assets = !app.get_home_open()
            && !app.get_comics_open()
            && !app.get_works_open()
            && !app.get_overview_open();
        let scope = state.borrow().scope;
        let global = app.get_find_range() == 2 || app.get_find_fallback() == index;
        if row.kind == 1
            && assets
            && !global
            && (app.get_find_range() == 1 || crate::inspect::minimum(&id).is_some())
        {
            app.invoke_narrow_assets(id.into());
        } else if row.kind == 2 {
            if app.get_loading() || app.get_catalog_error() {
                return;
            }
            let Some(folder) = app.get_folders().iter().find(|f| f.id.as_str() == id) else {
                return;
            };
            if folder.series && app.get_library() {
                // Stage the filter before visit starts the first page, even across series.
                app.global::<crate::SeriesHub>()
                    .set_requested(filter.as_deref().unwrap_or("all").into());
            } else if filter.is_some() {
                return;
            }
            app.invoke_visit(2, folder.id, folder.name);
        } else if row.kind == 10 {
            let board = app.global::<crate::Board>();
            if !board
                .invoke_find_titles()
                .iter()
                .any(|n| n.id.as_str() == id)
            {
                return;
            }
            board.set_requested_note(id.into());
            app.invoke_show_board();
            if !app.get_board_open() {
                board.set_requested_note(Default::default());
                return;
            }
        } else if row.kind == 9 {
            app.invoke_show_work(-1, id.into());
        } else if row.kind == 7 && assets && scope == 0 {
            let date = format!("저장일 {id}").into();
            if global {
                app.invoke_visit(1, date, Default::default());
            } else {
                app.invoke_narrow_assets(date);
            }
        } else if matches!(row.kind, 7 | 8) {
            app.invoke_show_home(id.into());
        } else if row.kind == 6 {
            if assets && global {
                app.invoke_global_tag(id.into(), row.name, excluded);
            } else {
                app.invoke_apply_tag(id.into(), row.name, excluded);
            }
        } else {
            app.invoke_visit(row.kind, id.into(), row.name);
        }
        if let Some(key) = recent.filter(|_| !assets && !app.get_find_open()) {
            remember(&app, &key);
        }
    });
}
