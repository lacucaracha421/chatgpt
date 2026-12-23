//! Publish a complete spread and keep the previous one on screen while loading.
use super::*;
#[cfg(feature = "home-account")]
use app_lib::library::native_manga::{SomiClient, SomiCommand};
use lite_image::{ImageLoader, ImageLookup};
use std::{thread, time::Instant};

type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

fn decode_page(bytes: &[u8], sample: bool) -> Option<Pixels> {
    const EDGE: u32 = 3200;
    if !sample && bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        if let Some(frame) = lite_image::page_jpeg(bytes, EDGE, |w, h| {
            crate::loader::Original(Pixels::new(w, h))
        }) {
            return Some(frame.0);
        }
    }
    #[cfg(feature = "home-account")]
    if !sample && bytes.get(8..12) == Some(b"WEBP") {
        if let Some(mut picture) = app_lib::library::native_manga::decode_page_webp(bytes) {
            if picture.width() > EDGE || picture.height() > EDGE {
                picture = picture.thumbnail(EDGE, EDGE);
            }
            let rgba = picture.into_rgba8();
            return Some(Pixels::clone_from_slice(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
            ));
        }
    }
    crate::works::decode_image(bytes, EDGE, sample)
}

struct Frame {
    number: i32,
    total: Option<i32>,
    pixels: Pixels,
}

struct Turn {
    start: i32,
    spread: bool,
    cover: bool,
    backwards: bool,
    remember: bool,
    trace: Option<(Instant, usize)>,
}

// A book owns its own workers. Replacing it invalidates queued tasks, including
// a late notification for the same page number in a different edition.
pub(super) struct Book {
    pages: Rc<ImageLoader<i32, Frame>>,
    reader: Arc<comics::Reader>,
    ahead: i32,
    online: Ticket,
    foreground: Arc<Mutex<std::ops::Range<i32>>>,
    turn: Option<Turn>,
}

#[derive(Clone)]
struct Source {
    media: Media,
    #[cfg(feature = "home-account")]
    client: Arc<SomiClient>,
}

impl Source {
    fn selected(s: &State, ui: &Comics<'_>) -> Option<Self> {
        Some(Self {
            media: s.cards.get(ui.get_selected() as usize)?.media.clone(),
            #[cfg(feature = "home-account")]
            client: s.somi.clone(),
        })
    }

    fn fetch(
        &self,
        reader: &comics::Reader,
        index: i32,
        online: bool,
        foreground: bool,
    ) -> Result<(i32, Vec<u8>, Option<i32>), String> {
        #[cfg(feature = "home-account")]
        if let Media::Somi {
            id, gone: false, ..
        } = &self.media
        {
            if !online {
                return Err("offline".into());
            }
            let reply = if foreground {
                self.client.request(SomiCommand::Page {
                    id: id.clone(),
                    number: index as u32 + 1,
                })?
            } else {
                self.client
                    .request(SomiCommand::PreparedPage {
                        id: id.clone(),
                        number: index as u32 + 1,
                    })
                    .map_err(|_| "offline")?
            };
            return Ok((
                reply.number as i32 - 1,
                reply.bytes,
                Some(reply.total as i32),
            ));
        }
        let page = reader.page(&self.media, index as usize, online, foreground);
        let (data, count) = page.ok_or(if online { "page" } else { "offline" })?;
        Ok((index, data, count.map(|n| n as i32)))
    }
}

fn first(index: i32, spread: bool, cover: bool) -> i32 {
    let offset = i32::from(cover);
    if spread && index >= offset {
        index - (index - offset) % 2
    } else {
        index
    }
}

fn paired(start: i32, total: i32, spread: bool, cover: bool) -> bool {
    spread && (!cover || start > 0) && start + 1 < total
}

impl Book {
    // Keep the in-flight neighbors desired during a turn, even when one half
    // of a spread is still loading. The visible pair always leads the queue.
    fn queue(&self, turn: &Turn, start: i32, total: i32, other: Option<i32>, look_ahead: bool) {
        let mut wanted: Vec<_> = other.into_iter().collect();
        if look_ahead && self.ahead > 0 {
            let count = self.ahead + i32::from(turn.spread);
            if turn.backwards {
                wanted.extend(((start - count).max(0)..start).rev());
            } else {
                let from = start + 1 + i32::from(other.is_some());
                wanted.extend(from..total.min(from + count));
            }
        }
        self.pages.request(Some(turn.start), &wanted);
    }

    fn new(app: &Trial, source: Source) -> Self {
        let reader = Arc::new(comics::Reader::default());
        let resolver = reader.clone();
        let online = Ticket::default();
        let active = online.clone();
        let foreground = Arc::new(Mutex::new(0..0));
        let selected = foreground.clone();
        let weak = app.as_weak();
        // Allow a previous spread to survive while the next one is being prepared.
        let (workers, ahead, budget) = match &source.media {
            Media::Catalog(..) | Media::Somi { .. } => (6, 7, 256),
            Media::Local { .. } => (2, 1, 128),
            Media::Sample(_) => (2, 0, 128),
        };
        let pages = ImageLoader::with_decoder(
            budget,
            workers,
            move |index: &i32| {
                let requested = selected.lock().unwrap().contains(index);
                let network = active.load(Ordering::Acquire);
                let (number, bytes, total) = source.fetch(&resolver, *index, network, requested)?;
                let pixels = decode_page(&bytes, matches!(source.media, Media::Sample(_)))
                    .ok_or("decode")?;
                let size = pixels.as_bytes().len();
                Ok((
                    Frame {
                        number,
                        total,
                        pixels,
                    },
                    size,
                ))
            },
            move |_| {
                let _ =
                    weak.upgrade_in_event_loop(|app| app.global::<Comics>().invoke_pages_ready());
            },
        );
        Self {
            pages: Rc::new(pages),
            reader,
            ahead,
            online,
            foreground,
            turn: None,
        }
    }
}

// Start with disk. After the same dwell as the desktop catalog, prepare
// the opening pages while the detail is still open. Never open a Somi post here.
pub(super) fn prime(app: &Trial, s: &mut State, index: usize) {
    let ui = app.global::<Comics>();
    let Some(card) = s.cards.get(index) else {
        return;
    };
    if !matches!(card.media, Media::Local { .. } | Media::Catalog(..)) || card.pages == 0 {
        return;
    }
    let Some(source) = Source::selected(s, &ui) else {
        return;
    };
    let book = Book::new(app, source);
    let pair = paired(0, card.pages, ui.get_spread(), ui.get_cover_single());
    book.pages.request(Some(0), if pair { &[1] } else { &[] });
    if s.online && matches!(card.media, Media::Catalog(..)) {
        let pages = Rc::downgrade(&book.pages);
        let online = book.online.clone();
        let count = card.pages.min(3);
        slint::Timer::single_shot(std::time::Duration::from_millis(250), move || {
            let Some(pages) = pages.upgrade() else { return };
            if online.swap(true, Ordering::AcqRel) {
                return;
            }
            for index in 0..count {
                if matches!(pages.lookup(index), ImageLookup::Error(_)) {
                    pages.evict(index);
                }
            }
            pages.request(Some(0), &(1..count).collect::<Vec<_>>());
        });
    }
    s.book = Some(book);
}

pub(super) fn clear(ui: &Comics<'_>) {
    ui.set_page(-1);
    ui.set_reading(false);
    ui.set_image(Image::default());
    ui.set_second_image(Image::default());
    ui.set_previews(Default::default());
    ui.set_page_failed(false);
    ui.set_second_failed(false);
}

fn publish(app: &Trial, data: &RefCell<State>) {
    let ui = app.global::<Comics>();
    let mut state = data.borrow_mut();
    let Some(book) = state.book.as_mut() else {
        return;
    };
    let Some(turn) = book.turn.as_ref() else {
        return;
    };
    let key = turn.start;
    let initial = book.pages.lookup(key);
    let (actual, total) = match &initial {
        ImageLookup::Loading => return,
        ImageLookup::Ready(frame) => (frame.number, frame.total.unwrap_or(ui.get_pages())),
        ImageLookup::Error(_) => (key.max(0), ui.get_pages()),
    };
    let start = first(actual, turn.spread, turn.cover);
    let pair = paired(start, total, turn.spread, turn.cover);
    let other = start + 1;
    let second = pair.then(|| book.pages.lookup(other));
    // A disk-only prime can finish just as reading starts. Retry that miss
    // with the active reader, but never loop on a failed online request.
    let mut retry = false;
    if book.online.load(Ordering::Acquire) {
        for (i, entry) in [(key, Some(&initial)), (other, second.as_ref())] {
            if matches!(entry,Some(ImageLookup::Error(e)) if e=="offline") {
                book.pages.evict(i);
                retry = true;
            }
        }
    }
    if retry || matches!(second, Some(ImageLookup::Loading)) {
        book.queue(turn, start, total, pair.then_some(other), true);
        return;
    }
    let turn = book.turn.take().unwrap();
    let (leading, trailing) = (initial, second);
    let valid = matches!(leading, ImageLookup::Ready(_))
        && !matches!(trailing, Some(ImageLookup::Error(_)));
    let trace = turn.trace;
    book.queue(&turn, start, total, pair.then_some(other), valid);
    let Some(card) = state.cards.get(ui.get_selected() as usize) else {
        return;
    };
    let media = &card.media;
    #[cfg(feature = "home-account")]
    if valid && turn.remember && ui.get_pick_reader() && ui.get_editable() {
        if let Media::Catalog(_, id, _) = media {
            ui.invoke_remember_pick(id.to_string().into(), start + 1, total);
        }
    }
    #[cfg(feature = "home-account")]
    if valid && turn.remember && ui.get_editable() {
        if let Media::Somi { id, .. } = media {
            let id = id.clone();
            let client = state.somi.clone();
            let ticket = state.reader.clone();
            thread::spawn(move || {
                if !ticket.load(Ordering::Relaxed) {
                    let _ = client.request(SomiCommand::Remember {
                        id,
                        number: start as u32 + 1,
                    });
                }
            });
        }
    }
    if valid && !ui.get_pick_reader() && !ui.get_board() && !ui.get_split() {
        let media = media.clone();
        state.progress.retain(|(key, _)| key != &media);
        if start > 0 {
            state.progress.push_front((media, start));
        } else {
            state.set_resume(&media, 0);
        }
        if state.progress.len() > 16 {
            if let Some((old, _)) = state.progress.pop_back() {
                state.set_resume(&old, 0);
            }
        }
        let top = ui.get_offset();
        let strip = ui.get_strip_height();
        state.refresh_progress(&ui);
        if top < -strip {
            ui.set_offset(top + strip - ui.get_strip_height());
        }
    }
    drop(state);
    ui.set_reading(false);
    #[cfg(feature = "home-account")]
    for page in std::iter::once(&leading).chain(trailing.as_ref()) {
        if let ImageLookup::Error(reason) = page {
            if matches!(reason.as_str(), "SOMI_LOGIN_REQUIRED" | "SOMI_POST_GONE") {
                somi::fail(&ui, reason);
                return;
            }
        }
    }
    ui.set_pages(total);
    ui.set_page(start);
    ui.set_page_failed(matches!(leading, ImageLookup::Error(_)));
    ui.set_second_failed(matches!(trailing, Some(ImageLookup::Error(_))));
    let image = |page: ImageLookup<Frame>| match page {
        ImageLookup::Ready(frame) => Image::from_rgba8(frame.pixels.clone()),
        _ => Image::default(),
    };
    ui.set_image(image(leading));
    ui.set_second_image(trailing.map(image).unwrap_or_default());
    if let Some((started, hits)) = trace {
        println!(
            "Reader {} {start} {hits} {}",
            turn.spread,
            started.elapsed().as_micros()
        );
    }
}

pub(super) fn bind(app: &Trial, state: Rc<RefCell<State>>, online: bool) {
    let panel = app.global::<Comics>();
    let weak = app.as_weak();
    let data = state.clone();
    panel.on_pages_ready(move || {
        if let Some(app) = weak.upgrade() {
            publish(&app, &data);
        }
    });
    let weak = app.as_weak();
    let data = state.clone();
    panel.on_read(move |page| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        if page < 0 {
            s.reader.store(true, Ordering::Relaxed);
            s.previews.store(true, Ordering::Relaxed);
            if ui.get_catalog() {
                if let Some(book) = s.book.as_mut() {
                    book.turn = None;
                    book.pages.request(None, &[]);
                }
            } else {
                s.book = None;
            }
            clear(&ui);
            return;
        }
        let total = ui.get_pages();
        if page >= total && !(ui.get_board() && page == 0) {
            return;
        }
        let Some(source) = Source::selected(&s, &ui) else {
            return;
        };
        let trace = !online
            && matches!(source.media, Media::Local { .. })
            && std::env::var_os("LAKOMICS_BENCH_MANGA").is_some();
        let started = Instant::now();
        let opening = ui.get_page() < 0 || (ui.get_board() && total == 0);
        let spread = ui.get_spread();
        let cover = ui.get_cover_single();
        let requested = first(page, spread, cover);
        let pair = paired(requested, total, spread, cover);
        s.reader.store(true, Ordering::Relaxed);
        s.reader = Ticket::default();
        // Resolve the saved position first so both pages of a resumed spread
        // can start together. Only this user-initiated action opens the post.
        #[cfg(feature = "home-account")]
        if let Media::Somi {
            id, gone: false, ..
        } = &source.media
        {
            if online && (opening || (s.book.is_none() && ui.get_page_failed())) {
                let ticket = s.reader.clone();
                let weak = app.as_weak();
                let id = id.clone();
                ui.set_page(0);
                ui.set_reading(true);
                ui.set_page_failed(false);
                thread::spawn(move || {
                    let result = source.client.request(SomiCommand::Open { id });
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        if ticket.load(Ordering::Relaxed) {
                            return;
                        }
                        let ui = app.global::<Comics>();
                        match result {
                            Ok(post) => {
                                let page = post.number as i32 - 1;
                                ui.set_pages(post.total as i32);
                                ui.set_page(page);
                                ui.invoke_read(page);
                            }
                            Err(reason) => {
                                ui.set_reading(false);
                                ui.set_page_failed(true);
                                somi::fail(&ui, &reason);
                            }
                        }
                    });
                });
                return;
            }
        }
        let book = s.book.get_or_insert_with(|| Book::new(&app, source));
        *book.foreground.lock().unwrap() = requested..requested + 1 + i32::from(pair);
        book.online.store(online, Ordering::Release);
        let mut hits = 0;
        let second = requested + 1;
        let adjacent: &[i32] = if pair {
            std::slice::from_ref(&second)
        } else {
            &[]
        };
        for index in std::iter::once(&requested).chain(adjacent) {
            match book.pages.lookup(index) {
                ImageLookup::Ready(_) => hits += 1,
                ImageLookup::Error(_) => book.pages.evict(index),
                ImageLookup::Loading => {}
            }
        }
        let turn = Turn {
            start: requested,
            spread,
            cover,
            backwards: requested < ui.get_page(),
            remember: !opening && page != ui.get_page(),
            trace: trace.then_some((started, hits)),
        };
        ui.set_page(requested);
        ui.set_reading(true);
        book.queue(&turn, requested, total, pair.then_some(second), true);
        book.turn = Some(turn);
        drop(s);
        publish(&app, &data);
    });

    let weak = app.as_weak();
    panel.on_thumbnails(move |from, to| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = state.borrow_mut();
        s.previews.store(true, Ordering::Relaxed);
        let total = ui.get_pages();
        let to = to.min(total);
        if from < 0 || from >= to || ui.get_page() < 0 {
            ui.set_previews(Default::default());
            return;
        }
        let Some(source) = Source::selected(&s, &ui) else {
            return;
        };
        let old = ui.get_previews();
        let base = ui.get_preview_start();
        let mut pending = Vec::new();
        let frames = (from..to)
            .map(|i| {
                let image = if !ui.get_reading() && i == ui.get_page() {
                    ui.get_image()
                } else if !ui.get_reading() && i == ui.get_page() + 1 && ui.get_paired() {
                    ui.get_second_image()
                } else {
                    (i >= base)
                        .then(|| old.row_data((i - base) as usize))
                        .flatten()
                        .unwrap_or_default()
                };
                if image.size().width == 0 {
                    pending.push(i);
                }
                image
            })
            .collect::<Vec<_>>();
        ui.set_preview_start(from);
        ui.set_previews(ModelRc::new(VecModel::from(frames)));
        if pending.is_empty() {
            return;
        }
        let ticket = Ticket::default();
        s.previews = ticket.clone();
        let Some(reader) = s.book.as_ref().map(|book| book.reader.clone()) else {
            return;
        };
        let weak = app.as_weak();
        thread::spawn(move || {
            for index in pending {
                if ticket.load(Ordering::Relaxed) {
                    return;
                }
                let Ok((actual, bytes, _)) = source.fetch(&reader, index, online, true) else {
                    continue;
                };
                if ticket.load(Ordering::Relaxed) {
                    return;
                }
                if actual != index {
                    continue;
                }
                let Some(frame) = crate::works::decode_image(
                    &bytes,
                    600,
                    matches!(source.media, Media::Sample(_)),
                ) else {
                    continue;
                };
                let cancel = ticket.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    if !cancel.load(Ordering::Relaxed) {
                        app.global::<Comics>()
                            .get_previews()
                            .set_row_data((index - from) as usize, Image::from_rgba8(frame));
                    }
                });
            }
        });
    });
}
