//! A page turn publishes both halves together. Preview requests never advance the saved position.
use super::*;
#[cfg(feature = "home-account")]
use app_lib::library::native_manga::{SomiClient, SomiCommand};
use std::{collections::VecDeque, thread};

type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

#[derive(Default)]
pub(super) struct Book {
    reader: comics::Reader,
    frames: VecDeque<(i32, Pixels)>,
}

impl Book {
    fn remember(&mut self, index: i32, frame: Pixels) {
        // Keep room for two spreads, bounded independently of page count and resolution.
        let bytes = frame.as_bytes().len();
        self.frames.retain(|(i, _)| *i != index);
        while self.frames.len() >= 4
            || (!self.frames.is_empty()
                && bytes
                    + self
                        .frames
                        .iter()
                        .map(|(_, f)| f.as_bytes().len())
                        .sum::<usize>()
                    > 64 * 1024 * 1024)
        {
            self.frames.pop_front();
        }
        self.frames.push_back((index, frame));
    }
}

struct Source {
    media: Media,
    online: bool,
    #[cfg(feature = "home-account")]
    client: Arc<SomiClient>,
}

impl Source {
    fn selected(s: &State, ui: &Comics<'_>, online: bool) -> Option<Self> {
        Some(Self {
            media: s.cards.get(ui.get_selected() as usize)?.media.clone(),
            online,
            #[cfg(feature = "home-account")]
            client: s.somi.clone(),
        })
    }

    fn fetch(
        &self,
        book: &mut Book,
        index: i32,
        resume: bool,
        total: &mut i32,
    ) -> Result<(i32, Vec<u8>), String> {
        #[cfg(feature = "home-account")]
        if let Media::Somi {
            id, gone: false, ..
        } = &self.media
        {
            if !self.online {
                return Err("offline".into());
            }
            let reply = self.client.request(SomiCommand::Page {
                id: id.clone(),
                number: (!resume).then_some(index as u32 + 1),
            })?;
            *total = reply.total as i32;
            return Ok((reply.number as i32 - 1, reply.bytes));
        }
        let (data, count) = book
            .reader
            .page(&self.media, index as usize, self.online)
            .ok_or("page")?;
        if let Some(n) = count {
            *total = n as i32;
        }
        Ok((index, data))
    }

    fn frame(
        &self,
        book: &mut Book,
        index: i32,
        resume: bool,
        total: &mut i32,
        ticket: &Ticket,
    ) -> Result<(i32, Pixels), String> {
        if let Some(entry) = book.frames.iter().find(|(i, _)| *i == index && !resume) {
            return Ok(entry.clone());
        }
        let (actual, bytes) = self.fetch(book, index, resume, total)?;
        if ticket.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let pixels =
            crate::works::decode_image(&bytes, 3200, matches!(self.media, Media::Sample(_)))
                .ok_or("decode")?;
        book.remember(actual, pixels.clone());
        Ok((actual, pixels))
    }
}

// Warm only local or already cached data on the detail screen. Never open a
// remote title (especially a Somi post) as a side effect of selecting a card.
pub(super) fn prime(s: &State, index: usize, spread: bool, cover: bool) {
    let Some(card) = s.cards.get(index) else {
        return;
    };
    if !matches!(card.media, Media::Local(..) | Media::Catalog(..)) || card.pages == 0 {
        return;
    }
    let book = s.book.clone();
    let media = card.media.clone();
    let cancel = s.reader.clone();
    let end = if spread && !cover && card.pages > 1 {
        2
    } else {
        1
    };
    thread::spawn(move || prepare(&book, &media, 0..end, false, &cancel));
}

fn prepare(
    book: &Mutex<Book>,
    media: &Media,
    range: std::ops::Range<i32>,
    online: bool,
    cancel: &Ticket,
) {
    for index in range {
        let mut reader = {
            let state = book.lock().unwrap();
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            if state.frames.iter().any(|(i, _)| *i == index) {
                continue;
            }
            state.reader.clone()
        };
        // Don't hold the foreground reader lock during disk, network or decode work.
        let resolved = online && reader.resolved();
        let Some((data, _)) = reader.page(media, index as usize, resolved) else {
            return;
        };
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(frame) = crate::works::decode_image(&data, 3200, false) else {
            return;
        };
        let mut state = book.lock().unwrap();
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        state.remember(index, frame);
    }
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

fn first(index: i32, spread: bool, cover: bool) -> i32 {
    let offset = i32::from(cover);
    if spread && index >= offset {
        index - (index - offset) % 2
    } else {
        index
    }
}

pub(super) fn bind(app: &Trial, state: Rc<RefCell<State>>, online: bool) {
    let panel = app.global::<Comics>();
    let weak = app.as_weak();
    let data = state.clone();
    panel.on_read(move |page| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = data.borrow_mut();
        if page < 0 {
            s.reader.store(true, Ordering::Relaxed);
            s.previews.store(true, Ordering::Relaxed);
            s.book = Default::default();
            clear(&ui);
            return;
        }
        let Some(source) = Source::selected(&s, &ui, online) else {
            return;
        };
        let mut total = ui.get_pages();
        if page >= total && !(ui.get_board() && page == 0) {
            return;
        }
        let trace = !online
            && matches!(source.media, Media::Local(..))
            && std::env::var_os("LAKOMICS_BENCH_MANGA").is_some();
        let started = std::time::Instant::now();
        let opening = ui.get_page() < 0 || (ui.get_board() && total == 0);
        #[cfg(feature = "home-account")]
        let remember = !opening && page != ui.get_page();
        let spread = ui.get_spread();
        let cover = ui.get_cover_single();
        let requested = first(page, spread, cover);
        let backwards = requested < ui.get_page();
        let ticket = Ticket::default();
        s.reader.store(true, Ordering::Relaxed);
        s.reader = ticket.clone();
        let book = s.book.clone();
        ui.set_page(requested);
        ui.set_reading(true);
        let weak = app.as_weak();
        thread::spawn(move || {
            let shared = book;
            let mut book = shared.lock().unwrap();
            if ticket.load(Ordering::Relaxed) {
                return;
            }
            let hits = if trace {
                book.frames
                    .iter()
                    .filter(|(i, _)| {
                        *i == requested
                            || (spread && (!cover || requested > 0) && *i == requested + 1)
                    })
                    .count()
            } else {
                0
            };
            // Somi can resume on the trailing page of a spread.
            let resume = opening && matches!(source.media, Media::Somi { .. });
            let initial = source.frame(&mut book, requested, resume, &mut total, &ticket);
            let actual = initial.as_ref().map_or(requested, |(i, _)| *i);
            let start = first(actual, spread, cover);
            let pair = spread && (!cover || start > 0) && start + 1 < total;
            let (leading, trailing) = if pair && !ticket.load(Ordering::Relaxed) {
                if actual == start {
                    (
                        initial,
                        Some(source.frame(&mut book, start + 1, false, &mut total, &ticket)),
                    )
                } else {
                    (
                        source.frame(&mut book, start, false, &mut total, &ticket),
                        Some(initial),
                    )
                }
            } else {
                (initial, None)
            };
            drop(book);
            let next = if backwards {
                first((start - 1).max(0), spread, cover)..start
            } else {
                let from = start + if pair { 2 } else { 1 };
                from..total.min(from + if spread { 2 } else { 1 })
            };
            let ahead = matches!(source.media, Media::Local(..) | Media::Catalog(..))
                && leading.is_ok()
                && !trailing.as_ref().is_some_and(Result::is_err);
            let media = source.media.clone();
            let cancel = ticket.clone();
            let _ = weak.upgrade_in_event_loop(move |app| {
                if ticket.load(Ordering::Relaxed) {
                    return;
                }
                let ui = app.global::<Comics>();
                ui.set_reading(false);
                #[cfg(feature = "home-account")]
                for reason in leading
                    .as_ref()
                    .err()
                    .into_iter()
                    .chain(trailing.as_ref().and_then(|v| v.as_ref().err()))
                {
                    if matches!(reason.as_str(), "SOMI_LOGIN_REQUIRED" | "SOMI_POST_GONE") {
                        somi::fail(&ui, reason);
                        return;
                    }
                }
                ui.set_pages(total);
                ui.set_page(start);
                ui.set_page_failed(leading.is_err());
                ui.set_second_failed(trailing.as_ref().is_some_and(Result::is_err));
                ui.set_image(
                    leading
                        .ok()
                        .map(|(_, p)| Image::from_rgba8(p))
                        .unwrap_or_default(),
                );
                ui.set_second_image(
                    trailing
                        .and_then(Result::ok)
                        .map(|(_, p)| Image::from_rgba8(p))
                        .unwrap_or_default(),
                );
                if trace {
                    println!(
                        "Reader {spread} {requested} {hits} {}",
                        started.elapsed().as_micros()
                    );
                }
                #[cfg(feature = "home-account")]
                if let Media::Somi { id, .. } = source.media {
                    if remember
                        && ui.get_editable()
                        && !ui.get_page_failed()
                        && !ui.get_second_failed()
                    {
                        thread::spawn(move || {
                            if !ticket.load(Ordering::Relaxed) {
                                let _ = source.client.request(SomiCommand::Remember {
                                    id,
                                    number: start as u32 + 1,
                                });
                            }
                        });
                    }
                }
            });
            if ahead {
                prepare(&shared, &media, next, online, &cancel);
            }
        });
    });

    let weak = app.as_weak();
    panel.on_thumbnails(move |from, to| {
        let app = weak.unwrap();
        let ui = app.global::<Comics>();
        let mut s = state.borrow_mut();
        s.previews.store(true, Ordering::Relaxed);
        let mut total = ui.get_pages();
        let to = to.min(total);
        if from < 0 || from >= to || ui.get_page() < 0 {
            ui.set_previews(Default::default());
            return;
        }
        let Some(source) = Source::selected(&s, &ui, online) else {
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
        let book = s.book.clone();
        let weak = app.as_weak();
        thread::spawn(move || {
            for index in pending {
                let bytes = {
                    let mut book = book.lock().unwrap();
                    if ticket.load(Ordering::Relaxed) {
                        return;
                    }
                    source.fetch(&mut book, index, false, &mut total)
                };
                let Ok((actual, bytes)) = bytes else { continue };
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
