//! Artist and album indices share a thumbnail worker across the sidebar and overview.
use super::{
    artist_data, artists,
    layout::Images,
    library::{self, Query},
    loader, thumb_cache, ArtistHub, Group, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    ops::Range,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
};

const ARTISTS: [&str; 7] = [
    "모래빛",
    "새벽 우체국",
    "Lune",
    "초록유리",
    "Mina K.",
    "파도상점",
    "Rin",
];
const ALBUMS: [&str; 3] = ["이번 달의 장면", "인물 레퍼런스", "푸른 색감"];

pub fn artist(id: usize) -> &'static str {
    ARTISTS[id % ARTISTS.len()]
}

pub fn matches(id: usize, q: &Query) -> bool {
    match q.area {
        1 => artist(id) == q.group_id,
        2 => album_match(id, &q.group_id, q.direct_only),
        3 => id % 9 == 0,
        4 => {
            super::home::sample_saved(id)
                && super::calendar::sample_date(id).to_string() == q.group_id
        }
        _ => true,
    }
}

fn album_match(id: usize, name: &str, direct: bool) -> bool {
    ALBUMS[id % ALBUMS.len()] == name || (!direct && name == ALBUMS[0] && id % 3 == 1)
}

#[derive(Clone)]
pub(super) struct Entry {
    pub group: library::Group,
    pub pictures: Images,
}

pub(super) fn catalog(
    root: &std::path::Path,
    area: i32,
    safe_only: bool,
) -> Result<Vec<Entry>, String> {
    Ok(entries(library::groups(root, area, safe_only)?))
}

fn entries(groups: Vec<library::Group>) -> Vec<Entry> {
    groups
        .into_iter()
        .map(|mut group| {
            let pictures = Images::catalog(std::mem::take(&mut group.covers));
            Entry { group, pictures }
        })
        .collect()
}

pub(super) fn samples(area: i32, safe_only: bool) -> Vec<Entry> {
    let names: &[&str] = if area == 1 { &ARTISTS } else { &ALBUMS };
    names
        .iter()
        .map(|&name| {
            let child = area == 2 && name == ALBUMS[1];
            let ids: Vec<_> = (0..1008)
                .filter(|&id| !safe_only || (id != 2 && id != 4))
                .filter(|&id| {
                    if area == 1 {
                        artist(id) == name
                    } else {
                        album_match(id, name, false)
                    }
                })
                .collect();
            let count = ids.len() as i32;
            let pictures = Images::Sample(Arc::new(
                ids.into_iter()
                    .filter(|&id| id != 2 && id != 4)
                    .take(3)
                    .collect(),
            ));
            let group = library::Group {
                aliases: Vec::new(),
                icon_key: String::new(),
                color_key: String::new(),
                id: name.into(),
                name: name.into(),
                count,
                first_saved: "9.26".into(),
                last_saved: "10.31".into(),
                depth: i32::from(child),
                subtitle: if child {
                    ALBUMS[0].into()
                } else {
                    String::new()
                },
                covers: vec![],
            };
            Entry { group, pictures }
        })
        .collect()
}

/// The last complete listing of each index. A return visit draws it at once
/// and replaces it only if the fresh read differs.
#[derive(Clone)]
struct Listing {
    entries: Arc<Vec<Entry>>,
    hub: Option<Arc<artist_data::Hub>>,
    stamp: u64,
}

static LISTINGS: Mutex<Vec<((PathBuf, i32, bool, u32), Listing)>> = Mutex::new(Vec::new());

fn remembered(key: &(PathBuf, i32, bool, u32)) -> Option<Listing> {
    let kept = LISTINGS.lock().unwrap_or_else(|e| e.into_inner());
    kept.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

fn read_listing(key: &(PathBuf, i32, bool, u32)) -> Result<Listing, String> {
    let (root, area, safe_only, seed) = key;
    // The two artist reads are independent and take about as long.
    let managed = (*area == 1 && !safe_only).then(|| {
        let root = root.clone();
        std::thread::spawn(move || library::artist_groups(&root).map(entries))
    });
    let hub = managed
        .is_some()
        .then(|| artist_data::load(root, *seed, &[]).ok())
        .flatten();
    let managed = managed.and_then(|read| read.join().ok());
    let entries = match (&hub, managed) {
        (Some(_), Some(rows)) => rows?,
        _ => catalog(root, *area, *safe_only)?,
    };
    let listing = Listing {
        stamp: stamp(&entries, hub.as_ref()),
        entries: Arc::new(entries),
        hub: hub.map(Arc::new),
    };
    let mut kept = LISTINGS.lock().unwrap_or_else(|e| e.into_inner());
    // Another seed is another set of picks. Only the latest one can return.
    kept.retain(|(k, _)| (&k.0, k.1, k.2) != (root, *area, *safe_only));
    kept.push((key.clone(), listing.clone()));
    Ok(listing)
}

/// Read the artist index ahead of the first visit.
pub(super) fn warm(root: &std::path::Path) {
    let key = (root.to_owned(), 1, false, 0);
    if remembered(&key).is_none() {
        let _ = read_listing(&key);
    }
}

// Everything the index can show. The day changes the picks with their reasons.
fn stamp(entries: &[Entry], hub: Option<&artist_data::Hub>) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    for Entry { group: g, pictures } in entries {
        (&g.id, &g.name, &g.subtitle, &g.aliases, &g.icon_key, &g.color_key).hash(&mut h);
        (&g.first_saved, &g.last_saved, g.depth, g.count).hash(&mut h);
        if let Images::Catalog(items) = pictures {
            for item in items.read().unwrap().iter() {
                (&item.id, &item.thumbnail).hash(&mut h);
            }
        }
        if let Some(f) = hub.and_then(|hub| hub.flags.get(&g.id)) {
            (f.main, f.pinned, f.hidden, f.reposter, f.recent_count, &f.last_saved_at).hash(&mut h);
        }
    }
    if let Some(hub) = hub {
        (hub.main_min_count, hub.recent_min_count, hub.recent_days).hash(&mut h);
        (hub.unknown_none, hub.unknown_source, hub.source_fillable).hash(&mut h);
        (&hub.today, &hub.source_token, &hub.merges).hash(&mut h);
        format!("{:?}", hub.source_preview).hash(&mut h);
    }
    h.finish()
}

struct Job {
    featured: bool,
    index: usize,
    pictures: Images,
    count: usize,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    entries: Arc<Vec<Entry>>,
    rows: Vec<Group>,
    artist_order: Vec<(String, String)>,
    featured: Vec<usize>,
    seed: u32,
    filtered: Vec<usize>,
    ranges: [Range<usize>; 2],
    pending: HashMap<usize, Arc<AtomicBool>>,
    revision: usize,
}

impl State {
    fn clear_visible(&mut self) {
        for (_, flag) in self.pending.drain() {
            flag.store(true, Ordering::Relaxed);
        }
        self.ranges = Default::default();
        self.filtered.clear();
    }

    fn publish(&mut self, app: &Trial, incoming: Arc<Vec<Entry>>, data: Option<&artist_data::Hub>) {
        // A changed listing keeps the covers that are already on screen.
        let shown: HashMap<_, _> = app
            .get_places()
            .iter()
            .filter(|row| row.covers.row_count() > 0)
            .map(|row| (row.id, row.covers))
            .collect();
        self.entries = incoming;
        self.artist_order.clear();
        if app.get_area() == 1 {
            self.artist_order.extend(self.entries.iter().map(|entry| {
                let g = &entry.group;
                let date = data
                    .and_then(|h| h.flags.get(&g.id))
                    .and_then(|f| f.last_saved_at.clone())
                    .unwrap_or_else(|| g.last_saved.clone());
                (g.name.to_lowercase(), date)
            }));
        }
        self.rows = self
            .entries
            .iter()
            .map(|entry| {
                let g = &entry.group;
                let flags = data.and_then(|h| h.flags.get(&g.id));
                Group {
                    icon_key: g.icon_key.as_str().into(),
                    color_key: g.color_key.as_str().into(),
                    id: g.id.as_str().into(),
                    name: g.name.as_str().into(),
                    subtitle: g.subtitle.as_str().into(),
                    first_saved: g.first_saved.as_str().into(),
                    last_saved: g.last_saved.as_str().into(),
                    count: g.count,
                    depth: g.depth,
                    pinned: flags.is_some_and(|f| f.pinned),
                    hidden: flags.is_some_and(|f| f.hidden),
                    reposter: flags.is_some_and(|f| f.reposter),
                    main: flags.is_none_or(|f| f.main || f.pinned),
                    covers: shown.get(g.id.as_str()).cloned().unwrap_or_default(),
                    ..Default::default()
                }
            })
            .collect();
        if app.get_area() == 1 {
            artists::present(app, self.rows.clone(), data);
            self.pick(app, data.map_or(&[], |h| h.today.as_slice()));
        }
        let visible = self
            .rows
            .iter()
            .filter(|row| !row.hidden && !row.reposter)
            .count();
        app.set_places_count(visible as i32);
    }

    fn pick(&mut self, app: &Trial, today: &[(String, String)]) {
        // Featured rows may belong to a different tier than the visible grid.
        let mut picks: Vec<_> = today
            .iter()
            .filter_map(|(id, reason)| {
                let i = self
                    .rows
                    .iter()
                    .position(|row| row.id.as_str() == id && !row.hidden && !row.reposter)?;
                Some((i, reason.as_str()))
            })
            .collect();
        if picks.is_empty() {
            picks = self
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| !row.hidden && !row.reposter)
                .take(4)
                .map(|(i, _)| (i, ""))
                .collect();
        }
        if !picks.is_empty() {
            // The same candidate can win several days in a row. Rotate like
            // the PC hub and avoid repeating the lead on a manual re-pick.
            let turn = self.seed as usize % picks.len();
            picks.rotate_left(turn);
            if picks.len() > 1
                && app
                    .global::<ArtistHub>()
                    .get_today()
                    .row_data(0)
                    .is_some_and(|old| old.id == self.rows[picks[0].0].id)
            {
                picks.rotate_left(1);
            }
        }
        self.pending.retain(|key, cancelled| {
            if *key >= self.filtered.len() {
                cancelled.store(true, Ordering::Relaxed);
                false
            } else {
                true
            }
        });
        self.featured = picks.iter().map(|p| p.0).collect();
        let ui = app.global::<ArtistHub>();
        let previous = ui.get_today();
        ui.set_today(artists::model(
            picks
                .into_iter()
                .map(|(i, reason)| {
                    let mut row = self.rows[i].clone();
                    row.reason = reason.into();
                    if let Some(old) = previous.iter().find(|r| r.id == row.id) {
                        row.covers = old.covers;
                    }
                    row
                })
                .collect(),
        ));
    }

    fn filter(&mut self, text: &str, section: i32, order: i32) -> ModelRc<Group> {
        self.clear_visible();
        let text = text.trim().to_lowercase();
        for (i, row) in self.rows.iter().enumerate() {
            let matches = match section {
                3 => row.hidden,
                4 => row.reposter,
                _ if row.hidden || row.reposter => false,
                _ if !text.is_empty() => true,
                0 => row.main,
                1 => !row.main && row.count > 1,
                2 => !row.main && row.count == 1,
                _ => true,
            };
            if !matches
                || (!text.is_empty()
                    && !row.name.to_lowercase().contains(&text)
                    && !row.subtitle.to_lowercase().contains(&text)
                    && !self.entries[i].group.aliases.iter().any(|alias| {
                        let key = text.trim_start_matches('@');
                        !key.is_empty() && alias.to_lowercase().contains(key)
                    }))
            {
                continue;
            }
            self.filtered.push(i);
        }
        // Keep source indices paired with their cover jobs. Album order and
        // the pinned main shelf retain their own display order.
        if order >= 0 && self.artist_order.len() == self.rows.len() {
            self.filtered.sort_by(|&a, &b| {
                let (na, da) = &self.artist_order[a];
                let (nb, db) = &self.artist_order[b];
                match order {
                    1 => db.cmp(da),
                    2 => self.rows[b]
                        .count
                        .cmp(&self.rows[a].count)
                        .then_with(|| db.cmp(da)),
                    _ => std::cmp::Ordering::Equal,
                }
                .then_with(|| na.cmp(nb))
                .then_with(|| self.rows[a].id.as_str().cmp(self.rows[b].id.as_str()))
            });
        }
        artists::model(
            self.filtered
                .iter()
                .map(|&i| self.rows[i].clone())
                .collect(),
        )
    }

    fn visible(&mut self, app: &Trial, jobs: &mpsc::Sender<Job>) {
        let mut needed: BTreeSet<_> = self.ranges.iter().cloned().flatten().collect();
        let ui = app.global::<ArtistHub>();
        let len = self.filtered.len();
        if app.get_area() == 1 && ui.get_section() == 0 && app.get_place_filter().is_empty() {
            needed.extend(len..len + self.featured.len());
        }
        let rows = app.get_places();
        self.pending.retain(|i, cancelled| {
            if needed.contains(i) {
                return true;
            }
            cancelled.store(true, Ordering::Relaxed);
            if let Some(mut row) = rows.row_data(*i) {
                row.covers = Default::default();
                rows.set_row_data(*i, row);
            }
            false
        });
        for index in needed {
            let featured = index >= len;
            let source = if featured {
                self.featured.get(index - len)
            } else {
                self.filtered.get(index)
            };
            let Some(&id) = source else {
                continue;
            };
            if self.pending.contains_key(&index) {
                continue;
            }
            let pictures = self.entries[id].pictures.clone();
            let count = match &pictures {
                Images::Catalog(rows) => rows.read().unwrap().len(),
                Images::Sample(ids) => ids.len(),
            };
            let cancelled = Arc::new(AtomicBool::new(false));
            self.pending.insert(index, cancelled.clone());
            // Covers seen a moment ago appear with their row.
            if let Images::Catalog(items) = &pictures {
                let ready: Option<Vec<_>> = items
                    .read()
                    .unwrap()
                    .iter()
                    .take(3)
                    .map(|item| thumb_cache::get(&item.thumbnail).map(Image::from_rgb8))
                    .collect();
                if let Some(covers) = ready.filter(|covers| !covers.is_empty()) {
                    let (rows, index) = if featured {
                        (ui.get_today(), index - len)
                    } else {
                        (rows.clone(), index)
                    };
                    if let Some(mut row) = rows.row_data(index) {
                        row.covers = ModelRc::from(Rc::new(VecModel::from(covers)));
                        rows.set_row_data(index, row);
                    }
                    continue;
                }
            }
            let _ = jobs.send(Job {
                index: if featured { index - len } else { index },
                featured,
                pictures,
                count,
                cancelled,
            });
        }
    }
}

fn worker(app: &Trial, fixture: Option<PathBuf>) -> mpsc::Sender<Job> {
    let weak = app.as_weak();
    let (tx, rx) = mpsc::channel::<Job>();
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..4 {
        let (weak, rx, fixture) = (weak.clone(), rx.clone(), fixture.clone());
        std::thread::spawn(move || loop {
            let Ok(job) = rx.lock().unwrap().recv() else {
                break;
            };
            let mut buffers = Vec::new();
            for i in 0..job.count {
                if buffers.len() == 3 || job.cancelled.load(Ordering::Relaxed) {
                    break;
                }
                if let Ok(rgb) = loader::decode(fixture.as_deref(), &job.pictures, i, false) {
                    buffers.push(rgb);
                }
            }
            if buffers.is_empty() {
                continue;
            }
            let _ = weak.upgrade_in_event_loop(move |app| {
                if job.cancelled.load(Ordering::Relaxed) || app.get_private_mode() {
                    return;
                }
                let rows = if job.featured {
                    app.global::<ArtistHub>().get_today()
                } else {
                    app.get_places()
                };
                if let Some(mut row) = rows.row_data(job.index) {
                    let covers: Vec<_> = buffers.into_iter().map(Image::from_rgb8).collect();
                    row.covers = ModelRc::from(Rc::new(VecModel::from(covers)));
                    rows.set_row_data(job.index, row);
                }
            });
        });
    }
    tx
}

fn bind_counts(app: &Trial, root: Option<PathBuf>) {
    let weak = app.as_weak();
    let revision = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    app.on_request_counts(move || {
        let app = weak.unwrap();
        let safe = app.get_safe_only();
        let ticket = revision.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(root) = root.clone() else {
            let ids = (0..1008).filter(|&i| !safe || !matches!(i, 2 | 4));
            let unfiled = Query {
                area: 3,
                ..Default::default()
            };
            let counts = vec![
                ids.clone().count() as i32,
                ARTISTS.len() as i32,
                ALBUMS.len() as i32,
                ids.filter(|&i| matches(i, &unfiled)).count() as i32,
            ];
            app.set_sidebar_counts(ModelRc::new(VecModel::from(counts)));
            return;
        };
        let weak = app.as_weak();
        let pending = revision.clone();
        std::thread::spawn(move || {
            let counts = library::sidebar_counts(&root, safe);
            let _ = weak.upgrade_in_event_loop(move |app| {
                if pending.load(Ordering::Relaxed) != ticket || app.get_safe_only() != safe {
                    return;
                }
                app.set_sidebar_counts(ModelRc::new(VecModel::from(
                    counts.unwrap_or([-1; 4]).to_vec(),
                )));
            });
        });
    });
    app.invoke_request_counts();
}

pub fn attach(app: &Trial, root: Option<PathBuf>, fixture: Option<PathBuf>) {
    bind_counts(app, root.clone());
    let state = Rc::new(RefCell::new(State::default()));
    let jobs = worker(app, fixture);
    let owned = state.clone();
    let queue = jobs.clone();
    let directory = root.clone();
    let weak = app.as_weak();
    app.global::<ArtistHub>().on_reroll(move || {
        let app = weak.unwrap();
        let ui = app.global::<ArtistHub>();
        if app.get_area() != 1
            || app.get_private_mode()
            || ui.get_shuffling()
            || app.get_places_loading()
        {
            return;
        }
        let mut view = owned.borrow_mut();
        view.seed = view.seed.wrapping_add(1);
        let seed = view.seed;
        let revision = view.revision;
        let Some(root) = directory
            .clone()
            .filter(|_| ui.get_details() && !app.get_safe_only())
        else {
            view.pick(&app, &[]);
            view.visible(&app, &queue);
            return;
        };
        ui.set_shuffling(true);
        let weak = app.as_weak();
        let pending = owned.clone();
        let queue = queue.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(artist_data::load(&root, seed, &[]));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            let Some(app) = weak.upgrade() else {
                return;
            };
            let mut view = pending.borrow_mut();
            if view.revision != revision || app.get_private_mode() || app.get_safe_only() {
                return;
            }
            app.global::<ArtistHub>().set_shuffling(false);
            if let Ok(Ok(data)) = result {
                view.pick(&app, &data.today);
                view.visible(&app, &queue);
            }
        })
        .unwrap();
    });
    let weak = app.as_weak();
    let visible = state.clone();
    app.on_load_covers(move |sidebar, start, end| {
        let app = weak.unwrap();
        if app.get_private_mode() {
            return;
        }
        let mut view = visible.borrow_mut();
        view.ranges[usize::from(sidebar)] = start.max(0) as usize..end.max(0) as usize;
        view.visible(&app, &jobs);
    });
    let weak = app.as_weak();
    let filter = state.clone();
    app.on_filter_places(move |text| {
        let app = weak.unwrap();
        let section = if app.get_area() == 1 {
            app.global::<ArtistHub>().get_section()
        } else {
            5
        };
        let order = if app.get_area() == 1 && section != 0 {
            app.global::<ArtistHub>().get_order()
        } else {
            -1
        };
        let rows = filter.borrow_mut().filter(&text, section, order);
        app.set_places(rows);
        app.invoke_refresh_covers();
    });
    let weak = app.as_weak();
    app.on_request_places(move || {
        let app = weak.unwrap();
        let area = app.get_area();
        let safe_only = app.get_safe_only();
        let load = matches!(area, 1 | 2) && !app.get_private_mode();
        let revision = {
            let mut view = state.borrow_mut();
            view.clear_visible();
            view.entries = Default::default();
            view.rows.clear();
            view.artist_order.clear();
            view.featured.clear();
            view.revision += 1;
            view.revision
        };
        let ui = app.global::<ArtistHub>();
        ui.set_today(Default::default());
        ui.set_shuffling(false);
        ui.set_details(false);
        ui.set_editable(false);
        ui.set_artists(Default::default());
        ui.set_selected(Default::default());
        ui.invoke_rediscover(Default::default());
        ui.set_candidates(Default::default());
        ui.set_pairs_left(Default::default());
        ui.set_pairs_right(Default::default());
        ui.set_pair_indices(Default::default());
        ui.set_profile(Default::default());
        ui.set_target(Default::default());
        ui.set_other(Default::default());
        ui.invoke_close();
        if area != 1 || safe_only {
            ui.set_section(0);
        }
        app.set_places(Default::default());
        app.set_places_count(0);
        app.set_places_error(false);
        app.set_places_loading(load);
        if !load {
            return;
        }
        let Some(root) = root.clone() else {
            state
                .borrow_mut()
                .publish(&app, Arc::new(samples(area, safe_only)), None);
            app.set_places_loading(false);
            app.invoke_filter_places(app.get_place_filter());
            return;
        };
        let weak = app.as_weak();
        let state = state.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        let key = (root, area, safe_only, state.borrow().seed);
        // Stay in the loading state: the earlier rows are only a picture of the
        // index until the fresh read confirms them.
        let earlier = remembered(&key);
        if let Some(listing) = &earlier {
            let mut view = state.borrow_mut();
            view.publish(&app, listing.entries.clone(), listing.hub.as_deref());
            drop(view);
            app.invoke_filter_places(app.get_place_filter());
        }
        let earlier = earlier.map(|listing| listing.stamp);
        std::thread::spawn(move || {
            let _ = tx.send(read_listing(&key));
        });
        slint::spawn_local(async move {
            let listing = rx.await.unwrap_or_else(|_| Err(String::new()));
            if state.borrow().revision != revision {
                return;
            }
            let Some(app) = weak.upgrade() else {
                return;
            };
            app.set_places_loading(false);
            if app.get_private_mode() || app.get_area() != area || app.get_safe_only() != safe_only
            {
                return;
            }
            match listing {
                Ok(listing) if earlier == Some(listing.stamp) => {}
                Ok(listing) => {
                    // A second publication is not a request for other picks.
                    app.global::<ArtistHub>().set_today(Default::default());
                    let mut view = state.borrow_mut();
                    view.publish(&app, listing.entries, listing.hub.as_deref());
                    drop(view);
                    app.invoke_filter_places(app.get_place_filter());
                }
                Err(_) => {
                    state.borrow_mut().clear_visible();
                    app.set_places(Default::default());
                    app.set_places_error(true);
                }
            }
        })
        .unwrap();
    });
}
