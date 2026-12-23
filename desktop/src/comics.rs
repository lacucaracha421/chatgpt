//! Online catalog and local series share the UI, never their media paths.
use super::{
    library::comics::{self, Card, Media, Query},
    ComicLink, ComicTile, Comics, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
};
mod detail;
mod reader;
mod picks;
#[cfg(feature = "home-account")]
pub(crate) use picks::bind_positions;
#[cfg(feature = "home-account")]
mod somi;
#[cfg(feature = "home-account")]
pub(crate) mod updates;
#[cfg(feature = "home-account")]
mod visibility;
#[cfg(feature = "home-account")]
mod preferences;
#[cfg(feature = "home-account")]
mod maintenance;
#[cfg(feature = "home-account")]
mod review;
#[cfg(feature = "home-account")]
mod recovery;
#[cfg(feature = "home-account")]
mod local;
#[cfg(feature = "home-account")]
mod orphans;
#[cfg(feature = "home-account")]
mod imports;
type Ticket = Arc<AtomicBool>;
type Request = (
    Media,
    Ticket,
    futures_channel::oneshot::Sender<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
);

#[derive(Default)]
struct State {
    online: bool,
    #[cfg(feature = "home-account")]
    somi: Arc<app_lib::library::native_manga::SomiClient>,
    cards: Vec<Card>,
    tiles: Rc<VecModel<ComicTile>>,
    active: HashMap<usize, Ticket>,
    query: Option<Query>,
    page: u32,
    pending: Ticket,
    index: Ticket,
    reader: Ticket,
    previews: Ticket,
    book: Option<reader::Book>,
    recent: Rc<RefCell<VecDeque<(Media, Image)>>>,
    // Exact editions only. This strip belongs to the open workspace, not library history.
    progress: VecDeque<(Media, i32)>,
    refresh_local_covers: bool,
    refresh_catalog_covers: bool,
    versions: Vec<Card>,
    edition_jobs: HashMap<usize, Ticket>,
    detail: Ticket,
    labels: Arc<comics::Labels>,
    fetching: Ticket,
    suggesting: Ticket,
}
impl State {
    fn set_resume(&self, media: &Media, page: i32) -> Option<usize> {
        let i = self.cards.iter().position(|c| &c.media == media)?;
        let mut tile = self.tiles.row_data(i)?;
        if page >= tile.pages {
            return None;
        }
        if tile.resume_page != page {
            tile.resume_page = page;
            self.tiles.set_row_data(i, tile);
        }
        Some(i)
    }

    fn refresh_progress(&self, ui: &Comics<'_>) {
        let mut indices = Vec::with_capacity(4);
        for (media, page) in &self.progress {
            if let Some(i) = self.set_resume(media, *page) {
                if indices.len() < 4 {
                    indices.push(i as i32);
                }
            }
        }
        if !ui.get_continuing().iter().eq(indices.iter().copied()) {
            ui.set_continuing(ModelRc::new(VecModel::from(indices)));
        }
    }

    fn close_detail(&mut self) {
        self.detail.store(true, Ordering::Relaxed);
        self.previews.store(true, Ordering::Relaxed);
        self.book = Default::default();
        self.fetching.store(true, Ordering::Relaxed);
        self.reader.store(true, Ordering::Relaxed);
        self.versions.clear();
        for (_, ticket) in self.edition_jobs.drain() {
            ticket.store(true, Ordering::Relaxed);
        }
    }
    fn clear(&mut self) {
        self.close_detail();
        self.suggesting.store(true, Ordering::Relaxed);
        for (_, ticket) in self.active.drain() {
            ticket.store(true, Ordering::Relaxed);
        }
        self.tiles = Rc::default();
        self.cards.clear();
        self.page = 0;
        self.query = None;
    }
}
fn title(text: &str) -> String {
    let mut plain = text.trim();
    while plain.starts_with(['[', '(']) {
        let mut depth = 0;
        let end = plain.char_indices().find(|(_, c)| {
            match c {
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                _ => {}
            }
            depth == 0
        });
        let Some((end, _)) = end else {
            break;
        };
        plain = plain[end + 1..].trim_start();
    }
    if plain.is_empty() {
        return text.into();
    }
    let korean = |c: char| ('가'..='힣').contains(&c);
    let mut short = plain;
    while short.ends_with([']', ')']) {
        let Some(at) = short.rfind(['[', '(']) else {
            break;
        };
        if short.ends_with(')') && short[at..].contains(korean) {
            break;
        }
        short = short[..at].trim_end();
    }
    if let Some(part) = short.split(['|', '｜']).find(|s| s.contains(korean)) {
        if short.contains(['|', '｜']) {
            return part.trim().into();
        }
        let start = part.find(korean).unwrap();
        let prefix = part[..start].trim_end();
        let digits = prefix.trim_end_matches(|c: char| c.is_ascii_digit());
        let start = if digits.len() < prefix.len() {
            digits.len()
        } else {
            start
        };
        return part[start..].trim().into();
    }
    plain.into()
}
fn gallery_url(card: &Card) -> Option<String> {
    match card.media {
        Media::Local {
            gallery: Some(id), ..
        } => Some(format!("https://k-hentai.org/r/{id}")),
        _ => None,
    }
}
fn tile(card: &Card, catalog: bool) -> ComicTile {
    ComicTile {
        title: if !catalog {
            card.title.as_str().into()
        } else {
            title(&card.title).into()
        },
        original: card.title.as_str().into(),
        gallery: gallery_url(card).unwrap_or_default().into(),
        local_id: match &card.media {
            Media::Local { id, .. } => id.as_str().into(),
            _ => Default::default(),
        },
        group: card.group.as_str().into(),
        work_id: match &card.media {
            Media::Catalog(_, id, _) => id.to_string().into(),
            _ => Default::default(),
        },
        artist: card.subtitle.as_str().into(),
        pages: card.pages,
        marked: card.marked,
        related: card.saved_other && !card.marked,
        versions: card.versions as i32,
        gone: matches!(&card.media, Media::Somi { gone: true, .. }),
        meta: card.meta.as_str().into(),
        language: card.language.as_str().into(),
        ..Default::default()
    }
}
fn cover_workers(
    count: usize,
    online: bool,
    network: Option<mpsc::Sender<Request>>,
) -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    let jobs = Arc::new(Mutex::new(rx));
    for _ in 0..count {
        let jobs = jobs.clone();
        let network = network.clone();
        std::thread::spawn(move || loop {
            let Ok((media, cancel, reply)) = jobs.lock().unwrap().recv() else {
                break;
            };
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            let Some(data) = media.load(None, online) else {
                if let (Some(queue), Media::Catalog(_, _, url)) = (&network, &media) {
                    if !url.is_empty() && !cancel.load(Ordering::Relaxed) {
                        let _ = queue.send((media, cancel, reply));
                    }
                }
                continue;
            };
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(p) =
                super::works::decode_image(&data, 440, matches!(media, Media::Sample(_)))
            {
                let _ = reply.send(p);
            }
        });
    }
    tx
}

fn page_count(total: u64) -> i32 {
    total
        .div_ceil(comics::SIZE as u64)
        .clamp(1, i32::MAX as u64) as i32
}

pub fn attach(app: &Trial, root: Option<PathBuf>, online: bool) {
    let panel = app.global::<Comics>();
    let state = Rc::new(RefCell::new(State {
        online,
        ..Default::default()
    }));
    let data = state.clone();
    let weak = app.as_weak();
    panel.on_catalog_changed(move |imported| {
        let mut state = data.borrow_mut();
        state
            .recent
            .borrow_mut()
            .retain(|(key, _)| !matches!(key, Media::Catalog(..)));
        if imported {
            state.labels = Arc::default();
            state.suggesting.store(true, Ordering::Relaxed);
            state.refresh_catalog_covers = true;
        }
    });
    let data = state.clone();
    panel.on_local_changed(move || {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        data.borrow_mut().refresh_local_covers = true;
        if app.get_comics_open() && ui.get_source() == 2 && !app.get_private_mode() {
            if ui.get_selected() >= 0 {
                ui.set_dirty(true);
            } else {
                ui.invoke_load(if ui.get_loading() {
                    0
                } else {
                    ui.get_list_page().max(1)
                });
            }
        }
    });
    let data = state.clone();
    let weak = app.as_weak();
    panel.on_open_gallery(move || {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if !app.get_comics_open()
            || app.get_private_mode()
            || ui.get_source() != 2
            || ui.get_page() < 0
        {
            return;
        }
        let url = data
            .borrow()
            .cards
            .get(ui.get_selected() as usize)
            .and_then(gallery_url);
        if let Some(url) = url {
            if webbrowser::open(&url).is_err() {
                ui.set_notice("원본 페이지 열기 실패".into());
            }
        }
    });
    panel.on_pack_tags(detail::layout);
    panel.on_visible_index(|links, tags, artists| {
        let rows = links
            .iter()
            .filter(|row| {
                !row.extra
                    || if row.namespace == "artist" {
                        artists
                    } else {
                        tags
                    }
            })
            .collect::<Vec<_>>();
        ModelRc::new(VecModel::from(rows))
    });
    // A slow network miss must not occupy the workers serving local files.
    let network = online.then(|| cover_workers(6, true, None));
    let tx = cover_workers(4, false, network);
    picks::attach(app, state.clone(), root.clone());
    bind_catalog(app, state.clone(), root.clone(), tx.clone());
    #[cfg(feature = "home-account")]
    if online && root.is_some() {
        somi::bind(app, state.clone());
    }
    let data = state.clone();
    let weak = app.as_weak();
    panel.on_session(move |open| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut state = data.borrow_mut();
        state.pending.store(true, Ordering::Relaxed);
        state.index.store(true, Ordering::Relaxed);
        state.clear();
        state.progress.clear();
        ui.set_continuing(Default::default());
        ui.set_pick_reader(false);
        if app.get_private_mode() {
            state.recent.borrow_mut().clear();
        }
        #[cfg(feature = "home-account")]
        somi::reset(&ui, &mut state);
        ui.set_rows(Default::default());
        ui.set_previous(Default::default());
        ui.set_list_page(1);
        ui.set_list_pages(0);
        ui.set_choices(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_notice(Default::default());
        ui.set_dirty(false);
        ui.set_links(Default::default());
        ui.set_folder_menu(false);
        ui.set_hover_manga(false);
        ui.set_recovery_open(false);
        ui.set_recovery_rows(Default::default());
        ui.set_review_open(false);
        ui.set_review_rows(Default::default());
        ui.invoke_import_action("cancel".into());
        ui.set_cleanup_open(false);
        ui.set_missing(Default::default());
        ui.set_missing_count(0);
        ui.set_local_folders(Default::default());
        detail::reset(&ui);
        reader::clear(&ui);
        ui.set_loading(false);
        ui.set_selected(-1);
        ui.set_more(false);
        ui.set_failed(false);
        ui.set_reveal_hidden(false);
        ui.set_blocked_tags(Default::default());
        ui.set_policy_ready(false);
        if !open {
            return;
        }
        drop(state);
        if ui.get_editable() {
            ui.invoke_read_policy();
        }
        ui.invoke_reload_index();
    });
    let data = state.clone();
    let weak = app.as_weak();
    let path = root.clone();
    panel.on_reload_index(move || {
        let app = weak.unwrap();
        if !app.get_comics_open() || app.get_private_mode() {
            return;
        }
        #[cfg(feature = "home-account")]
        if let Some(root) = path.clone() {
            let mut state = data.borrow_mut();
            state.index.store(true, Ordering::Relaxed);
            let weak = app.as_weak();
            let ticket = Ticket::default();
            state.index = ticket.clone();
            let labels = state.labels.clone();
            std::thread::spawn(move || {
                let Some(index) = comics::index(&root, &labels) else {
                    return;
                };
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if ticket.load(Ordering::Relaxed) {
                        return;
                    }
                    let list = index
                        .into_iter()
                        .map(|i| ComicLink {
                            label: i.label.into(),
                            filter: i.filter.into(),
                            namespace: i.namespace.into(),
                            raw: i.raw.into(),
                            pinned: i.pinned,
                            extra: i.extra,
                            more: i.more,
                            count: i.count,
                            heading: i.heading,
                            ..Default::default()
                        })
                        .collect::<Vec<_>>();
                    app.global::<Comics>()
                        .set_links(ModelRc::from(Rc::new(VecModel::from(list))));
                });
            });
        }
    });
    let data = state.clone();
    let weak = app.as_weak();
    panel.on_load(move |requested| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if app.get_private_mode() || !app.get_comics_open() || (requested > 0 && ui.get_loading()) {
            return;
        }
        let mut s = data.borrow_mut();
        #[cfg(feature = "home-account")]
        if !matches!(ui.get_source(), 1 | 4 | 5)
            && (ui.get_board_busy()
                || s.query
                    .as_ref()
                    .is_some_and(|q| matches!(q.source, 1 | 4 | 5)))
        {
            somi::reset(&ui, &mut s);
        }
        let current = || Query {
            source: ui.get_source(),
            sort: ui.get_sort(),
            japanese: ui.get_japanese(),
            reveal: ui.get_reveal_hidden(),
            days: (ui.get_days() > 0).then_some(ui.get_days() as u32),
            text: ui.get_text().trim().into(),
            filter: ui.get_filter().to_string(),
        };
        // Page navigation uses the submitted query, never an unfinished search draft.
        let q = if requested > 0 && !ui.get_failed() {
            s.query.clone().unwrap_or_else(current)
        } else {
            current()
        };
        s.pending.store(true, Ordering::Relaxed);
        s.close_detail();
        detail::reset(&ui);
        s.suggesting.store(true, Ordering::Relaxed);
        ui.set_choices(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_notice(Default::default());
        ui.set_dirty(false);
        ui.set_fetching(false);
        ui.set_login(false);
        let ticket = Ticket::default();
        s.pending = ticket.clone();
        let page = (requested.max(1) - 1) as u32;
        let other_page = if requested > 0 && q.source == 5 {
            (ui.get_other_page().max(1) - 1) as u32
        } else {
            0
        };
        let known_pages = if page != s.page && s.query.as_ref() == Some(&q) {
            ui.get_list_pages()
        } else {
            0
        };
        ui.set_previous(Default::default());
        ui.set_loading(true);
        ui.set_failed(false);
        ui.set_selected(-1);
        reader::clear(&ui);
        let (send, recv) = futures_channel::oneshot::channel();
        let path = root.clone();
        let cancel = ticket.clone();
        let query = q.clone();
        let (total_tx, total_rx) = futures_channel::oneshot::channel::<u64>();
        #[cfg(feature = "home-account")]
        let board = s.somi.clone();
        std::thread::spawn(move || {
            let read = |q: &Query, p| comics::read(path.as_deref(), q, p, cancel.clone());
            // A missing catalog or a signed-out board must leave the other pane usable.
            let other = (query.source == 5).then(|| {
                let q = Query {
                    source: 4,
                    sort: 5,
                    days: None,
                    filter: String::new(),
                    ..query.clone()
                };
                let result = read(&q, other_page);
                #[cfg(feature = "home-account")]
                if online
                    && matches!(&result,Err(e) if e==crate::library::WAL_ERROR)
                    && !cancel.load(Ordering::Relaxed)
                {
                    return board
                        .request(app_lib::library::native_manga::SomiCommand::Warm)
                        .and_then(|_| read(&q, other_page));
                }
                result
            });
            let result = read(&query, page);
            #[cfg(feature = "home-account")]
            let warm = online && page == 0 && matches!(query.source, 1 | 4) && result.is_ok();
            #[cfg(feature = "home-account")]
            let result = if online
                && matches!(query.source, 1 | 4)
                && matches!(result.as_ref(),Err(e) if e==crate::library::WAL_ERROR)
                && !cancel.load(Ordering::Relaxed)
            {
                // A cleanly closed original app may have checkpointed both sidecars.
                board
                    .request(app_lib::library::native_manga::SomiCommand::Warm)
                    .and_then(|_| comics::read(path.as_deref(), &query, page, cancel.clone()))
            } else {
                result
            };
            let count = known_pages == 0
                && matches!(query.source, 0 | 3 | 5)
                && result
                    .as_ref()
                    .is_ok_and(|r| r.total.is_none() && r.cards.len() == comics::SIZE);
            let _ = send.send((result, other));
            if count && !cancel.load(Ordering::Relaxed) {
                #[cfg(feature = "home-account")]
                if let Some(total) = path
                    .as_deref()
                    .and_then(|p| comics::catalog_total(p, &query, cancel.clone()))
                {
                    let _ = total_tx.send(total);
                }
            }
            #[cfg(feature = "home-account")]
            if warm && !cancel.load(Ordering::Relaxed) {
                let _ = board.request(app_lib::library::native_manga::SomiCommand::Warm);
            }
        });
        let weak = app.as_weak();
        let data = data.clone();
        slint::spawn_local(async move {
            let result = recv.await;
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Comics>();
            ui.set_loading(false);
            let (result, other) = result.unwrap_or_else(|_| (Err(String::new()), None));
            let split = other.is_some();
            let catalog_failed = split && result.is_err();
            let mut result = if split {
                result.unwrap_or_default()
            } else if let Ok(page) = result {
                page
            } else {
                let login = matches!(result, Err(ref msg) if msg=="SOMI_LOGIN_REQUIRED");
                if login {
                    data.borrow_mut().clear();
                    ui.set_continuing(Default::default());
                    ui.set_rows(Default::default());
                    ui.set_more(false);
                    ui.set_list_pages(0);
                }
                ui.set_login(login);
                ui.set_failed(true);
                return;
            };
            // The last bookmark may have disappeared while its detail was open.
            if page > 0 && !catalog_failed && result.cards.is_empty() {
                if split {
                    ui.invoke_load(page as i32);
                    return;
                }
                if ui.get_list_page() == page as i32 && data.borrow().query.as_ref() == Some(&q) {
                    // A full page can be the last one when no count is available.
                    ui.set_list_pages(page as i32);
                    ui.set_more(false);
                } else {
                    ui.invoke_load(page as i32);
                }
                return;
            }
            if split && requested == 0 {
                ui.set_reset_panes(ui.get_reset_panes().wrapping_add(1));
            }
            let count = result.cards.len();
            ui.set_main_count(count as i32);
            ui.set_main_failed(catalog_failed);
            if let Some(other) = other {
                ui.set_login(matches!(&other,Err(e) if e=="SOMI_LOGIN_REQUIRED"));
                ui.set_other_failed(other.is_err());
                let mut saved = other.unwrap_or_default();
                let pages = saved.total.map(page_count).unwrap_or(1).max(1);
                if other_page >= pages as u32 && !ui.get_other_failed() {
                    ui.set_other_page(pages);
                    ui.invoke_load(page as i32 + 1);
                    return;
                }
                ui.set_other_page(other_page as i32 + 1);
                ui.set_other_pages(pages);
                result.cards.append(&mut saved.cards);
            }
            let mut s = data.borrow_mut();
            let refresh = requested > 0 && s.page == page && s.query.as_ref() == Some(&q);
            let continuing = s.query.as_ref().is_some_and(|old| old.source == q.source);
            // Refreshing the first page can leave the series timestamp unchanged.
            // Discard both cache layers only after replacement rows are ready.
            let local_fresh = q.source == 2 && std::mem::take(&mut s.refresh_local_covers);
            let fresh = local_fresh
                || matches!(q.source, 0 | 3 | 5) && std::mem::take(&mut s.refresh_catalog_covers);
            if local_fresh {
                s.recent
                    .borrow_mut()
                    .retain(|(key, _)| !matches!(key, Media::Local { .. }));
            }
            let mut tiles = result
                .cards
                .iter()
                .enumerate()
                .map(|(i, card)| tile(card, matches!(q.source, 0 | 3 | 5) && i < count))
                .collect::<Vec<_>>();
            if continuing && !tiles.is_empty() && !s.cards.is_empty() {
                if !split {
                    ui.set_previous_offset(ui.get_offset() + ui.get_strip_height());
                    ui.set_previous(ui.get_rows());
                }
                // Keep only exact media matches. In particular a Somi cover
                // never survives a session boundary or a changed cover key.
                if !fresh {
                    for (card, item) in result.cards.iter().zip(&mut tiles) {
                        if let Some(i) = s.cards.iter().position(|old| old.media == card.media) {
                            if let Some(old) = s.tiles.row_data(i) {
                                item.cover = old.cover;
                            }
                        }
                    }
                }
            }
            s.clear();
            s.query = Some(q);
            s.page = page;
            let folders = result
                .folders
                .into_iter()
                .map(|item| ComicLink {
                    label: item.label.into(),
                    filter: item.filter.into(),
                    count: item.count,
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            ui.set_local_folders(ModelRc::new(VecModel::from(folders)));
            s.cards = result.cards;
            s.tiles = Rc::new(VecModel::from(tiles));
            if !refresh {
                ui.set_offset(0.);
            }
            ui.set_rows(ModelRc::from(s.tiles.clone()));
            s.refresh_progress(&ui);
            ui.set_list_page(page as i32 + 1);
            let pages = result.total.map(page_count).unwrap_or_else(|| {
                if count < comics::SIZE {
                    page as i32 + 1
                } else {
                    known_pages
                }
            });
            ui.set_list_pages(pages);
            ui.set_more(if pages > 0 {
                ui.get_list_page() < pages
            } else {
                count == comics::SIZE
            });
            ui.set_revision(ui.get_revision() + 1);
            drop(s);
            drop(app);
            if let Ok(total) = total_rx.await {
                if ticket.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(app) = weak.upgrade() {
                    let ui = app.global::<Comics>();
                    let pages = page_count(total);
                    ui.set_list_pages(pages);
                    ui.set_more(ui.get_list_page() < pages);
                }
            }
        })
        .unwrap();
    });
    let data = state.clone();
    #[cfg(feature = "home-account")]
    let window = app.as_weak();
    panel.on_range(move |first, last, other_first, other_last| {
        let mut s = data.borrow_mut();
        let span = first.max(0) as usize..s.cards.len().min(last.max(0) as usize);
        let right = other_first.max(0) as usize..s.cards.len().min(other_last.max(0) as usize);
        let tiles = s.tiles.clone();
        s.active.retain(|i, cancel| {
            if span.contains(i) || right.contains(i) {
                return true;
            }
            cancel.store(true, Ordering::Relaxed);
            if let Some(mut tile) = tiles.row_data(*i) {
                tile.cover = Image::default();
                tile.missing = false;
                tiles.set_row_data(*i, tile);
            }
            false
        });
        #[cfg(feature = "home-account")]
        let mut missing = Vec::new();
        for i in span.chain(right) {
            if s.active.contains_key(&i) {
                continue;
            }
            let cancel = Ticket::default();
            s.active.insert(i, cancel.clone());
            if tiles
                .row_data(i)
                .is_some_and(|tile| tile.cover.size().width > 0)
            {
                continue;
            }
            let media = s.cards[i].media.clone();
            let recent = s.recent.clone();
            if let Some((_, cover)) = recent.borrow().iter().find(|(key, _)| *key == media) {
                if let Some(mut tile) = tiles.row_data(i) {
                    tile.cover = cover.clone();
                    tiles.set_row_data(i, tile);
                }
                continue;
            }
            let (send, recv) = futures_channel::oneshot::channel();
            #[cfg(feature = "home-account")]
            if online {
                if let Media::Somi {
                    id,
                    path: Some(path),
                    gone: false,
                } = &s.cards[i].media
                {
                    missing.push((id.clone(), path.clone(), cancel.clone(), send));
                } else {
                    let _ = tx.send((s.cards[i].media.clone(), cancel.clone(), send));
                }
            } else {
                let _ = tx.send((s.cards[i].media.clone(), cancel.clone(), send));
            }
            #[cfg(not(feature = "home-account"))]
            let _ = tx.send((s.cards[i].media.clone(), cancel.clone(), send));
            let tiles = tiles.clone();
            slint::spawn_local(async move {
                let result = recv.await;
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(mut tile) = tiles.row_data(i) {
                    if let Ok(p) = result {
                        tile.cover = Image::from_rgba8(p);
                        // Catalog media includes its thumbnail URL and local media
                        // includes the series modification date. Never cache a miss.
                        if matches!(media, Media::Catalog(..) | Media::Local { .. }) {
                            let mut cache = recent.borrow_mut();
                            cache.retain(|(key, _)| *key != media);
                            cache.push_front((media, tile.cover.clone()));
                            cache.truncate(48);
                        }
                    } else {
                        tile.missing = true;
                    }
                    tiles.set_row_data(i, tile);
                }
            })
            .unwrap();
        }
        #[cfg(feature = "home-account")]
        if !missing.is_empty() {
            let latest = s.query.as_ref().is_some_and(|q| {
                q.source == 1 && q.sort == 3 && q.text.is_empty() && q.days.is_none()
            }) && first == 0
                && s.page == 0;
            let refresh = latest.then(|| (window.clone(), s.pending.clone()));
            somi::covers(s.somi.clone(), tx.clone(), missing, refresh);
        }
    });
    let weak = app.as_weak();
    let data = state.clone();
    panel.on_inspect(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        s.close_detail();
        ui.set_preferred(Default::default());
        ui.set_choices(Default::default());
        ui.set_notice(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_fetching(false);
        reader::clear(&ui);
        ui.set_selected(index);
        detail::show(&app, &mut s, index as usize);
        let editions =
            ui.get_catalog() && s.cards.get(index as usize).is_some_and(|c| c.versions > 1);
        drop(s);
        if editions {
            ui.invoke_list_editions();
        }
    });
    reader::bind(app, state, online);
}

fn bind_catalog(
    app: &Trial,
    state: Rc<RefCell<State>>,
    root: Option<PathBuf>,
    covers: mpsc::Sender<Request>,
) {
    let ui = app.global::<Comics>();
    let weak = app.as_weak();
    let data = state.clone();
    let lookup = Arc::new(Mutex::new((0, comics::Suggestions::default())));
    let path = root.clone();
    ui.on_suggest(move |term| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        s.suggesting.store(true, Ordering::Relaxed);
        ui.set_suggestions(Default::default());
        if term.trim().is_empty()
            || !matches!(ui.get_source(), 0 | 3 | 5)
            || !app.get_comics_open()
            || app.get_private_mode()
        {
            return;
        }
        let ticket = Ticket::default();
        s.suggesting = ticket.clone();
        let path = path.clone();
        let lookup = lookup.clone();
        let revision = ui.get_catalog_revision();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let mut lookup = lookup.lock().unwrap();
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            if lookup.0 != revision {
                *lookup = (revision, comics::Suggestions::default());
            }
            let rows = lookup.1.search(path.as_deref(), term.trim());
            let _ = weak.upgrade_in_event_loop(move |app| {
                let ui = app.global::<Comics>();
                if ticket.load(Ordering::Relaxed) || ui.get_catalog_revision() != revision
                    || ui.get_text() != term || ui.get_selected() >= 0
                {
                    return;
                }
                ui.set_suggestions(ModelRc::from(Rc::new(VecModel::from(
                    rows.into_iter()
                        .map(|r| ComicLink {
                            filter: r.filter.into(),
                            label: r.label.into(),
                            count: r.count,
                            heading: false,
                            ..Default::default()
                        })
                        .collect::<Vec<_>>(),
                ))));
            });
        });
    });
    let data = state.clone();
    let weak = app.as_weak();
    ui.on_list_editions(move || {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        let Some(card) = s.cards.get(ui.get_selected() as usize).cloned() else {
            return;
        };
        if card.versions < 2 || ui.get_fetching() || !s.versions.is_empty() {
            return;
        }
        ui.set_fetching(true);
        ui.set_notice(Default::default());
        let ticket = Ticket::default();
        s.fetching = ticket.clone();
        let path = root.clone();
        let jp = ui.get_japanese();
        let reveal = ui.get_reveal_hidden();
        let data = data.clone();
        let weak = app.as_weak();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(comics::editions(path.as_deref(), &card, jp, reveal));
        });
        slint::spawn_local(async move {
            let result = rx.await;
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Comics>();
            ui.set_fetching(false);
            let mut s = data.borrow_mut();
            let (versions, preferred) = result.ok().flatten().unwrap_or_default();
            ui.set_preferred(preferred.unwrap_or_default().into());
            s.versions = versions;
            if s.versions.is_empty() {
                ui.set_notice("판본 불러오기 실패".into());
                return;
            }
            let row = ui.get_selected() as usize;
            let active = s
                .versions
                .iter()
                .position(|c| c.media == s.cards[row].media);
            ui.set_edition(active.map_or(-1, |i| i as i32));
            let model = Rc::new(VecModel::from(
                s.versions.iter().map(|c| tile(c, true)).collect::<Vec<_>>(),
            ));
            ui.set_choices(ModelRc::from(model.clone()));
        })
        .unwrap();
    });
    let data = state.clone();
    let weak = app.as_weak();
    ui.on_edition_covers(move |from, to| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        let model = ui.get_choices();
        let span = from.max(0) as usize..s.versions.len().min(to.max(0) as usize);
        s.edition_jobs.retain(|i, cancel| {
            if span.contains(i) {
                return true;
            }
            cancel.store(true, Ordering::Relaxed);
            if let Some(mut choice) = model.row_data(*i) {
                choice.cover = Default::default();
                model.set_row_data(*i, choice);
            }
            false
        });
        for i in span {
            if s.edition_jobs.contains_key(&i) {
                continue;
            }
            let cancel = Ticket::default();
            s.edition_jobs.insert(i, cancel.clone());
            if i as i32 == ui.get_edition() {
                if let Some(item) = s
                    .tiles
                    .row_data(ui.get_selected() as usize)
                    .filter(|v| v.cover.size().width > 0)
                {
                    let mut choice = model.row_data(i).unwrap();
                    choice.cover = item.cover;
                    model.set_row_data(i, choice);
                    continue;
                }
            }
            let (send, recv) = futures_channel::oneshot::channel();
            let _ = covers.send((s.versions[i].media.clone(), cancel.clone(), send));
            let model = model.clone();
            slint::spawn_local(async move {
                let result = recv.await;
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(mut choice) = model.row_data(i) {
                    if let Ok(p) = result {
                        choice.cover = Image::from_rgba8(p);
                    } else {
                        choice.missing = true;
                    }
                    model.set_row_data(i, choice);
                }
            })
            .unwrap();
        }
    });
    let data = state.clone();
    let weak = app.as_weak();
    ui.on_select_edition(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let row = ui.get_selected();
        let i = row as usize;
        let mut s = data.borrow_mut();
        let Some(card) = s.versions.get(index as usize).cloned() else {
            return;
        };
        if ui.get_saving()
            || ui.get_page() >= 0
            || index == ui.get_edition()
            || s.cards.get(i).is_none_or(|c| c.group != card.group)
        {
            return;
        }
        if let Some(ticket) = s.active.remove(&i) {
            ticket.store(true, Ordering::Relaxed);
        }
        let mut item = tile(&card, true);
        if let Some(choice) = ui.get_choices().row_data(index as usize) {
            item.cover = choice.cover;
        }
        if item.cover.size().width > 0 {
            s.active.insert(i, Ticket::default());
        }
        s.tiles.set_row_data(i, item);
        s.cards[i] = card;
        s.refresh_progress(&ui);
        s.reader.store(true, Ordering::Relaxed);
        s.book = Default::default();
        ui.set_edition(index);
        detail::show(&app, &mut s, i);
        drop(s);
        ui.set_revision(ui.get_revision() + 1);
    });
    let data = state.clone();
    let weak = app.as_weak();
    ui.on_mark(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        #[cfg(feature = "home-account")]
        if ui.get_board() {
            somi::bookmark(&app, &data, index);
            return;
        }
        if !ui.get_editable()
            || ui.get_saving()
            || ui.get_loading()
            || (!ui.get_pick_reader() && !matches!(ui.get_source(), 0 | 3 | 5))
        {
            return;
        }
        let s = data.borrow();
        let Some(card) = s.cards.get(index as usize) else {
            return;
        };
        let Media::Catalog(_, id, _) = &card.media else {
            return;
        };
        ui.set_notice(Default::default());
        ui.invoke_persist(id.to_string().into(), !card.marked);
    });
    let weak = app.as_weak();
    ui.on_saved(move |key, saved| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = state.borrow_mut();
        let Some(i) = s.cards.iter().position(
            |c| matches!(&c.media,Media::Catalog(_,id,_) if id.to_string()==key.as_str()),
        ) else {
            return;
        };
        // A grouped hit only says whether *any* edition was saved. After
        // removing this one, check the remaining visible editions lazily.
        let refresh=!saved && s.cards[i].versions>1 && s.cards[i].saved_other;
        s.cards[i].marked = saved;
        for version in &mut s.versions {
            if matches!(&version.media,Media::Catalog(_,id,_) if id.to_string()==key.as_str()) {version.marked=saved;}
        }
        let any=s.versions.iter().any(|v|v.marked);
        for version in &mut s.versions {version.saved_other=any && !version.marked;}
        if !saved {s.cards[i].saved_other=false;}
        if let Some(mut t) = s.tiles.row_data(i) {
            t.marked = saved;
            t.related = !saved && s.cards[i].saved_other;
            s.tiles.set_row_data(i, t);
        }
        if matches!(ui.get_source(), 3 | 5) {
            ui.set_dirty(true);
        }
        if refresh {
            let card=s.cards[i].clone();
            let jp=ui.get_japanese();
            let reveal=ui.get_reveal_hidden();
            let model=s.tiles.clone();
            let state=state.clone();
            let (send,recv)=futures_channel::oneshot::channel();
            std::thread::spawn(move||{
                if let Media::Catalog(path,_,_)=&card.media {
                    let other=comics::editions(Some(path),&card,jp,reveal).is_some_and(|(v, _)| v.iter().any(|c| c.marked));
                    let _=send.send(other);
                }
            });
            slint::spawn_local(async move{
                if !matches!(recv.await,Ok(true)) {return;}
                let mut s=state.borrow_mut();
                if !Rc::ptr_eq(&s.tiles,&model) || s.cards[i].marked || !matches!(&s.cards[i].media,Media::Catalog(_,id,_) if id.to_string()==key.as_str()){return;}
                s.cards[i].saved_other=true;
                if let Some(mut t)=model.row_data(i){t.related=true;model.set_row_data(i,t);}
            }).unwrap();
        }
    });
}
