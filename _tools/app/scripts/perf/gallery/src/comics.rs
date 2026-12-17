//! Online catalog and local series share the UI, never their media paths.
use super::{
    library::comics::{self, Card, Media, Query},
    ComicLink, ComicTile, Comics, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
};
#[cfg(feature = "home-account")]
mod somi;
type Ticket = Arc<AtomicBool>;
type Request = (
    Media,
    Ticket,
    futures_channel::oneshot::Sender<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
);

#[derive(Default)]
struct State {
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
    book: Arc<Mutex<comics::Reader>>,
    versions: Vec<Card>,
    fetching: Ticket,
    suggesting: Ticket,
}
impl State {
    fn close_detail(&mut self) {
        self.book = Default::default();
        self.fetching.store(true, Ordering::Relaxed);
        self.reader.store(true, Ordering::Relaxed);
        self.versions.clear();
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
fn tile(card: &Card, catalog: bool) -> ComicTile {
    ComicTile {
        title: if !catalog {
            card.title.as_str().into()
        } else {
            title(&card.title).into()
        },
        original: card.title.as_str().into(),
        artist: card.subtitle.as_str().into(),
        pages: card.pages,
        marked: card.marked,
        related: card.saved_other && !card.marked,
        versions: card.versions as i32,
        gone: matches!(&card.media, Media::Somi { gone: true, .. }),
        meta: card.meta.as_str().into(),
        ..Default::default()
    }
}
fn covers(online: bool) -> mpsc::Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    let jobs = Arc::new(Mutex::new(rx));
    for _ in 0..4 {
        let jobs = jobs.clone();
        std::thread::spawn(move || loop {
            let Ok((media, cancel, reply)) = jobs.lock().unwrap().recv() else {
                break;
            };
            if cancel.load(Ordering::Relaxed) {
                continue;
            }
            let Some(data) = media.load(None, online) else {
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

pub fn attach(app: &Trial, root: Option<PathBuf>, online: bool) {
    let panel = app.global::<Comics>();
    let state = Rc::new(RefCell::new(State::default()));
    bind_catalog(app, state.clone(), root.clone());
    #[cfg(feature = "home-account")]
    if online && root.is_some() {
        somi::bind(app, state.clone());
    }
    let data = state.clone();
    let weak = app.as_weak();
    let path = root.clone();
    panel.on_session(move |open| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut state = data.borrow_mut();
        state.pending.store(true, Ordering::Relaxed);
        state.index.store(true, Ordering::Relaxed);
        state.clear();
        #[cfg(feature = "home-account")]
        somi::reset(&ui, &mut state);
        ui.set_rows(Default::default());
        ui.set_choices(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_notice(Default::default());
        ui.set_dirty(false);
        ui.set_links(Default::default());
        ui.set_tags(Default::default());
        ui.set_image(Default::default());
        ui.set_loading(false);
        ui.set_selected(-1);
        ui.set_page(-1);
        ui.set_more(false);
        ui.set_appending(false);
        ui.set_failed(false);
        if !open {
            return;
        }
        #[cfg(feature = "home-account")]
        if let Some(root) = path.clone() {
            let weak = app.as_weak();
            let ticket = Ticket::default();
            state.index = ticket.clone();
            std::thread::spawn(move || {
                let Some(index) = comics::index(&root) else {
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
                            count: i.count,
                            heading: i.heading,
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
    panel.on_load(move |append| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        if app.get_private_mode()
            || !app.get_comics_open()
            || (append && (ui.get_loading() || !ui.get_more()))
        {
            return;
        }
        let mut s = data.borrow_mut();
        #[cfg(feature = "home-account")]
        if !ui.get_board()
            && (ui.get_board_busy() || s.query.as_ref().is_some_and(|q| matches!(q.source, 1 | 4)))
        {
            somi::reset(&ui, &mut s);
        }
        let q = if append {
            let Some(q) = s.query.clone() else {
                return;
            };
            q
        } else {
            Query {
                source: ui.get_source(),
                sort: ui.get_sort(),
                japanese: ui.get_japanese(),
                days: (ui.get_days() > 0).then_some(ui.get_days() as u32),
                text: ui.get_text().trim().into(),
                filter: ui.get_filter().to_string(),
            }
        };
        s.pending.store(true, Ordering::Relaxed);
        s.close_detail();
        s.suggesting.store(true, Ordering::Relaxed);
        ui.set_choices(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_notice(Default::default());
        ui.set_dirty(false);
        ui.set_fetching(false);
        ui.set_login(false);
        let ticket = Ticket::default();
        s.pending = ticket.clone();
        let page = if append { s.page + 1 } else { 0 };
        ui.set_appending(append);
        ui.set_loading(true);
        ui.set_failed(false);
        ui.set_selected(-1);
        ui.set_page(-1);
        ui.set_image(Default::default());
        let (send, recv) = futures_channel::oneshot::channel();
        let path = root.clone();
        let cancel = ticket.clone();
        let query = q.clone();
        #[cfg(feature = "home-account")]
        let board = s.somi.clone();
        std::thread::spawn(move || {
            let result = comics::read(path.as_deref(), &query, page, cancel.clone());
            #[cfg(feature = "home-account")]
            let result = if online
                && matches!(query.source, 1 | 4)
                && matches!(result.as_ref(),Err(e) if e==crate::library::WAL_ERROR)
                && !cancel.load(Ordering::Relaxed)
            {
                // A cleanly closed original app may have checkpointed both sidecars.
                board
                    .request(app_lib::library::native_manga::SomiCommand::Status)
                    .and_then(|_| comics::read(path.as_deref(), &query, page, cancel))
            } else {
                result
            };
            let _ = send.send(result);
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
            let Ok(Ok(result)) = result else {
                let login = matches!(result, Ok(Err(ref msg)) if msg=="SOMI_LOGIN_REQUIRED");
                if login {
                    data.borrow_mut().clear();
                    ui.set_rows(Default::default());
                    ui.set_more(false);
                    ui.set_appending(false);
                }
                ui.set_login(login);
                ui.set_failed(true);
                return;
            };
            let mut s = data.borrow_mut();
            if !append {
                s.clear();
                ui.set_offset(0.);
            }
            s.query = Some(q.clone());
            s.page = page;
            let tiles = result
                .cards
                .iter()
                .map(|card| tile(card, matches!(q.source, 0 | 3)))
                .collect::<Vec<_>>();
            s.cards.extend(result.cards);
            s.tiles.extend(tiles);
            if !append {
                ui.set_rows(ModelRc::from(s.tiles.clone()));
            }
            ui.set_more(result.more);
            ui.set_revision(ui.get_revision() + 1);
        })
        .unwrap();
    });
    let tx = covers(online);
    let data = state.clone();
    panel.on_range(move |first, last| {
        let mut s = data.borrow_mut();
        let span = first.max(0) as usize..s.cards.len().min(last.max(0) as usize);
        let tiles = s.tiles.clone();
        s.active.retain(|i, cancel| {
            if span.contains(i) {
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
        for i in span {
            if s.active.contains_key(&i) {
                continue;
            }
            let cancel = Ticket::default();
            s.active.insert(i, cancel.clone());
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
            somi::covers(s.somi.clone(), tx.clone(), missing);
        }
    });
    let weak = app.as_weak();
    let data = state.clone();
    panel.on_inspect(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        s.close_detail();
        ui.set_choices(Default::default());
        ui.set_notice(Default::default());
        ui.set_suggestions(Default::default());
        ui.set_fetching(false);
        ui.set_page(-1);
        ui.set_image(Default::default());
        let tags = s
            .cards
            .get(index as usize)
            .map(|card| {
                card.tags
                    .iter()
                    .map(|(label, filter)| ComicLink {
                        label: label.as_str().into(),
                        filter: filter.as_str().into(),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        ui.set_tags(ModelRc::from(Rc::new(VecModel::from(tags))));
        ui.set_selected(index);
        ui.set_pages(s.cards.get(index as usize).map_or(0, |c| c.pages));
    });
    let weak = app.as_weak();
    panel.on_read(move |page| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = state.borrow_mut();
        s.reader.store(true, Ordering::Relaxed);
        let opening = ui.get_page() < 0;
        if page >= 0
            && (ui.get_selected() < 0 || (page >= ui.get_pages() && !(ui.get_board() && page == 0)))
        {
            return;
        }
        ui.set_page(page);
        ui.set_page_failed(false);
        if page < 0 {
            ui.set_image(Default::default());
            return;
        }
        let Some(card) = s.cards.get(ui.get_selected() as usize) else {
            return;
        };
        let media = card.media.clone();
        let book = s.book.clone();
        let ticket = Ticket::default();
        s.reader = ticket.clone();
        #[cfg(feature = "home-account")]
        if let Media::Somi {
            id, gone: false, ..
        } = &media
        {
            if online {
                somi::read_page(&app, &s, id.clone(), page, opening, ticket);
            } else {
                ui.set_page_failed(true);
            }
            return;
        }
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let mut reader = book.lock().unwrap();
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            let frame = reader
                .page(&media, page as usize, online)
                .and_then(|(data, count)| {
                    if ticket.load(Ordering::Relaxed) {
                        return None;
                    }
                    super::works::decode_image(&data, 3200, matches!(media, Media::Sample(_)))
                        .map(|frame| (frame, count))
                });
            let _ = weak.upgrade_in_event_loop(move |app| {
                if ticket.load(Ordering::Relaxed) {
                    return;
                }
                let ui = app.global::<Comics>();
                if let Some((frame, count)) = frame {
                    if let Some(n) = count {
                        ui.set_pages(n as i32);
                    }
                    ui.set_image(Image::from_rgba8(frame));
                } else {
                    ui.set_image(Default::default());
                    ui.set_page_failed(true);
                }
            });
        });
    });
}

fn bind_catalog(app: &Trial, state: Rc<RefCell<State>>, root: Option<PathBuf>) {
    let ui = app.global::<Comics>();
    let weak = app.as_weak();
    let data = state.clone();
    let lookup = Arc::new(Mutex::new(comics::Suggestions::default()));
    let path = root.clone();
    ui.on_suggest(move |term| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        s.suggesting.store(true, Ordering::Relaxed);
        ui.set_suggestions(Default::default());
        if term.trim().is_empty()
            || !matches!(ui.get_source(), 0 | 3)
            || !app.get_comics_open()
            || app.get_private_mode()
        {
            return;
        }
        let ticket = Ticket::default();
        s.suggesting = ticket.clone();
        let path = path.clone();
        let lookup = lookup.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let mut lookup = lookup.lock().unwrap();
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            let rows = lookup.search(path.as_deref(), term.trim());
            let _ = weak.upgrade_in_event_loop(move |app| {
                let ui = app.global::<Comics>();
                if ticket.load(Ordering::Relaxed) || ui.get_text() != term || ui.get_selected() >= 0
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
        if card.versions < 2 || ui.get_fetching() {
            return;
        }
        ui.set_fetching(true);
        ui.set_notice(Default::default());
        let ticket = Ticket::default();
        s.fetching = ticket.clone();
        let path = root.clone();
        let jp = ui.get_japanese();
        let data = data.clone();
        let weak = app.as_weak();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(comics::editions(path.as_deref(), &card, jp));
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
            s.versions = result.ok().flatten().unwrap_or_default();
            if s.versions.is_empty() {
                ui.set_notice("판본을 불러올 수 없어요".into());
                return;
            }
            ui.set_choices(ModelRc::from(Rc::new(VecModel::from(
                s.versions.iter().map(|c| tile(c, true)).collect::<Vec<_>>(),
            ))));
        })
        .unwrap();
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
        if s.cards.get(i).is_none_or(|c| c.group != card.group) {
            return;
        }
        if let Some(ticket) = s.active.remove(&i) {
            ticket.store(true, Ordering::Relaxed);
        }
        s.tiles.set_row_data(i, tile(&card, true));
        s.cards[i] = card;
        drop(s);
        ui.invoke_inspect(row);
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
            || !matches!(ui.get_source(), 0 | 3)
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
        if !saved {s.cards[i].saved_other=false;}
        if let Some(mut t) = s.tiles.row_data(i) {
            t.marked = saved;
            t.related = !saved && s.cards[i].saved_other;
            s.tiles.set_row_data(i, t);
        }
        if ui.get_source() == 3 {
            ui.set_dirty(true);
        }
        if refresh {
            let card=s.cards[i].clone();
            let jp=ui.get_japanese();
            let model=s.tiles.clone();
            let state=state.clone();
            let (send,recv)=futures_channel::oneshot::channel();
            std::thread::spawn(move||{
                if let Media::Catalog(path,_,_)=&card.media {
                    let other=comics::editions(Some(path),&card,jp).is_some_and(|v|v.iter().any(|c|c.marked));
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
