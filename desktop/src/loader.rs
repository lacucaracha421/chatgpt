//! Keep layout metadata for the full gallery but decoded thumbnails only near the viewport.
use super::{
    layout::{Images, Windows},
    media, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::Cell,
    collections::HashSet,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};

const PER_DAY: usize = 28;

fn hidden(app: &Trial, id: i32) -> bool {
    app.get_private_mode() || id == app.get_masked_index()
}

fn allow_original(app: &Trial, id: i32) -> bool {
    (0..app.get_total()).contains(&id)
        && !hidden(app, id)
        && app
            .get_video_lengths()
            .row_data(id as usize)
            .is_some_and(|s| s.is_empty())
}

fn read_media(
    root: Option<&Path>,
    source: &Images,
    id: usize,
    original: bool,
) -> std::io::Result<Vec<u8>> {
    let kind = if original { "asset" } else { "thumbnail" };
    match source {
        Images::Catalog(items) => {
            let item = items.read().unwrap()[id].clone();
            item.bytes(original)
        }
        Images::Sample(ids) => {
            let id = ids[id];
            if let Some(root) = root {
                std::fs::read(root.join(format!("{kind}-{id}.jpg")))
            } else {
                let (full, thumb) = media::PAIRS[id % PER_DAY];
                Ok(if original { full } else { thumb }.to_vec())
            }
        }
    }
}

pub(super) fn decode(
    root: Option<&Path>,
    source: &Images,
    id: usize,
    original: bool,
) -> image::ImageResult<SharedPixelBuffer<Rgb8Pixel>> {
    if !original {
        if let Images::Catalog(items) = source {
            if items.read().unwrap()[id].preparation != 0 {
                return Ok(SharedPixelBuffer::new(1, 1));
            }
        }
    }
    let bytes = read_media(root, source, id, original)?;
    let rgb = image::load_from_memory(&bytes)?.into_rgb8();
    Ok(SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

// Called off the event loop. Keep only the first visible batch concurrent,
// and let each worker stop between images on a navigation or a deadline.
pub(super) fn decode_batch(
    source: &Images,
    ids: &[usize],
    stop: impl Fn() -> bool + Sync,
) -> Vec<(usize, SharedPixelBuffer<Rgb8Pixel>)> {
    let next = AtomicUsize::new(0);
    let run = || {
        let mut decoded = Vec::new();
        while !stop() {
            let Some(&id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            if let Ok(image) = decode(None, source, id, false) {
                decoded.push((id, image));
            }
        }
        decoded
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (1..ids.len().min(3)).map(|_| scope.spawn(&run)).collect();
        let mut out = run();
        for worker in workers {
            out.extend(worker.join().unwrap());
        }
        out
    })
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    source: Images,
    windows: Windows,
    cached: Option<ModelRc<Image>>,
) {
    app.invoke_cancel_peek();
    let count = app.get_total() as usize;
    let session = app.get_session();
    let thumbs = source.clone();
    app.set_previews(
        cached
            .filter(|m| m.row_count() == count && !app.get_private_mode())
            .unwrap_or_else(|| {
                ModelRc::from(Rc::new(VecModel::from(vec![Image::default(); count])))
            }),
    );
    let (send, receive) = mpsc::channel::<(usize, usize)>();
    let wanted = Arc::new(Mutex::new(
        app.get_previews()
            .iter()
            .enumerate()
            .filter_map(|(i, image)| (image.size().width > 0).then_some(i))
            .collect::<HashSet<_>>(),
    ));
    let active = Arc::downgrade(&wanted);
    let visibility = Arc::new(AtomicUsize::new(0));
    let generation = visibility.clone();
    let generation_for_ui = visibility.clone();
    let weak = app.as_weak();
    let directory = root.clone();
    std::thread::spawn(move || {
        let mut seen = vec![false; count];
        let (mut unique, mut decoded) = (0, 0);
        for (epoch, id) in receive {
            let Some(current) = active.upgrade() else {
                break;
            };
            if generation.load(Ordering::Relaxed) != epoch || !current.lock().unwrap().contains(&id)
            {
                continue;
            }
            let result = decode(directory.as_deref(), &thumbs, id, false);
            if generation.load(Ordering::Relaxed) != epoch {
                continue;
            }
            if result.is_ok() {
                decoded += 1;
                if id >= seen.len() {
                    seen.resize(id + 1, false);
                }
                if !seen[id] {
                    seen[id] = true;
                    unique += 1;
                }
            }
            let valid = generation.clone();
            if weak
                .upgrade_in_event_loop(move |app| {
                    if app.get_session() != session
                        || valid.load(Ordering::Relaxed) != epoch
                        || hidden(&app, id as i32)
                    {
                        return;
                    }
                    app.set_unique_thumbs(unique);
                    app.set_thumb_decodes(decoded);
                    if current.lock().unwrap().contains(&id) {
                        match result {
                            Ok(buffer) => app
                                .get_previews()
                                .set_row_data(id, Image::from_rgb8(buffer)),
                            Err(_) => app.set_failed(true),
                        }
                    }
                })
                .is_err()
            {
                break;
            }
        }
    });
    let weak = app.as_weak();
    // Refresh only this tile. A whole-page reload would drop the current
    // selection and repeatedly disturb the scroll position on large imports.
    if let Images::Catalog(rows) = &source {
        let (items, wanted, send, visibility) = (
            rows.clone(),
            wanted.clone(),
            send.clone(),
            visibility.clone(),
        );
        let owner = app.as_weak();
        app.on_video_prepared(move |id, state, path| {
            let app = owner.unwrap();
            if app.get_session() != session || !matches!(state, 0 | 3) {
                return;
            }
            let index = {
                let Ok(mut rows) = items.write() else {
                    return;
                };
                let Some((i, row)) = rows
                    .iter_mut()
                    .enumerate()
                    .find(|(_, row)| row.id == id.as_str() && matches!(row.preparation, 1 | 2))
                else {
                    return;
                };
                row.thumbnail = PathBuf::from(path.as_str());
                row.preparation = state;
                i
            };
            app.get_video_states().set_row_data(index, state);
            if state == 0 && !hidden(&app, index as i32) && wanted.lock().unwrap().contains(&index)
            {
                let _ = send.send((visibility.load(Ordering::Relaxed), index));
            }
        });
    }
    // Preserve the gallery anchor while the viewer travels beyond its date group.
    app.on_preload(move |day| {
        let app = weak.unwrap();
        let next = windows.borrow().get(day as usize).cloned().unwrap_or(0..0);
        let position = app.get_viewer_position();
        let neighbors: Vec<_> = if position >= 0 {
            (position - 6..=position + 6)
                .map(|p| app.invoke_page_index(p))
                .filter(|&index| index >= 0)
                .collect()
        } else {
            Vec::new()
        };
        let epoch = visibility.load(Ordering::Relaxed);
        let model = app.get_previews();
        // Visit only the old and new windows, even far into a long gallery.
        let order = neighbors
            .into_iter()
            .map(|id| id as usize)
            .chain(next)
            .filter(|&id| !hidden(&app, id as i32))
            .collect::<Vec<_>>();
        let needed: HashSet<_> = order.iter().copied().collect();
        let mut old = std::mem::replace(&mut *wanted.lock().unwrap(), needed.clone());
        for id in old.difference(&needed) {
            model.set_row_data(*id, Image::default());
        }
        for id in order {
            if old.insert(id) {
                let _ = send.send((epoch, id));
            }
        }
    });
    // For a post, open-at immediately supplies the first viewer position.
    // Preloading against the empty page range would discard its ready covers.
    if !app.get_post_mode() {
        app.invoke_preload(app.get_day());
    }
    attach_viewer(app, root, source, session);
    let weak = app.as_weak();
    app.on_privacy_changed(move |hidden| {
        let app = weak.unwrap();
        if hidden {
            app.set_page_previews(Default::default());
        }
        // A completion from before a hide/reveal cycle must never repopulate the page.
        generation_for_ui.fetch_add(1, Ordering::Relaxed);
        app.invoke_load(app.get_current());
    });
}

pub(super) struct Original(pub(super) SharedPixelBuffer<slint::Rgba8Pixel>);

impl AsMut<[u8]> for Original {
    fn as_mut(&mut self) -> &mut [u8] {
        self.0.make_mut_bytes()
    }
}

type Originals = lite_image::ImageLoader<usize, Original>;

// A notification is only a hint. Resolve the current cache entry on the UI
// thread so a late completion cannot redisplay an image after Back or F8.
fn present(app: &Trial, loader: &Originals, id: i32) {
    let lens = app.get_current() < 0 && app.get_peek_id() == id;
    if !allow_original(app, id) || (!lens && app.get_current() != id) {
        return;
    }
    match loader.lookup(id as usize) {
        lite_image::ImageLookup::Ready(pixels) => {
            let image = Image::from_rgba8(pixels.0.clone());
            if lens {
                app.set_peek_image(image);
            } else {
                app.set_original(image);
                app.set_loaded(id);
            }
        }
        lite_image::ImageLookup::Error(_) => {
            if lens {
                app.invoke_cancel_peek();
            } else {
                app.set_failed(true);
            }
        }
        lite_image::ImageLookup::Loading => {}
    }
}

/// Play a GIF while it stays open. Only one frame is held at a time, so a long
/// animation cannot fill memory.
#[derive(Clone)]
struct Animation {
    root: Option<PathBuf>,
    source: Images,
    session: i32,
    turn: Arc<AtomicUsize>,
}

impl Animation {
    fn stop(&self) {
        self.turn.fetch_add(1, Ordering::Relaxed);
    }

    /// Call after `present`. The still original is already on screen by then.
    fn start(&self, app: &Trial, id: i32) {
        let gif = matches!(&self.source, Images::Catalog(items) if items.read().unwrap()
            .get(id as usize)
            .is_some_and(|item| item.is_gif()));
        if !gif || app.get_loaded() != id || app.get_current() != id {
            return;
        }
        let epoch = self.turn.fetch_add(1, Ordering::Relaxed) + 1;
        let (own, weak) = (self.clone(), app.as_weak());
        std::thread::spawn(move || {
            let Ok(bytes) = read_media(own.root.as_deref(), &own.source, id as usize, true) else {
                return;
            };
            own.play(&bytes, id, epoch, weak);
        });
    }

    fn play(&self, bytes: &[u8], id: i32, epoch: usize, weak: slint::Weak<Trial>) {
        use image::{codecs::gif::GifDecoder, AnimationDecoder, ImageDecoder};
        let mut due = Instant::now();
        loop {
            let Ok(decoder) = GifDecoder::new(std::io::Cursor::new(bytes)) else {
                return;
            };
            let (width, height) = decoder.dimensions();
            if width.max(height) > 4096 {
                return;
            }
            let mut frames = 0;
            for frame in decoder.into_frames().map_while(Result::ok) {
                let (ms, per) = frame.delay().numer_denom_ms();
                // Browsers also treat a missing or 10 ms delay as 100 ms.
                let delay = match ms / per.max(1) {
                    0..=10 => 100,
                    ms => u64::from(ms),
                };
                let pixels = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    frame.buffer().as_raw(),
                    width,
                    height,
                );
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                if self.turn.load(Ordering::Relaxed) != epoch {
                    return;
                }
                due = Instant::now() + Duration::from_millis(delay);
                let own = self.clone();
                let shown = weak.upgrade_in_event_loop(move |app| {
                    if own.turn.load(Ordering::Relaxed) != epoch {
                        return;
                    }
                    if app.get_session() == own.session
                        && app.get_current() == id
                        && allow_original(&app, id)
                    {
                        app.set_original(Image::from_rgba8(pixels));
                    } else {
                        own.stop();
                    }
                });
                if shown.is_err() {
                    return;
                }
                frames += 1;
            }
            if frames < 2 {
                return;
            }
        }
    }
}

fn attach_viewer(app: &Trial, root: Option<PathBuf>, source: Images, session: i32) {
    let animation = Animation {
        root: root.clone(),
        source: source.clone(),
        session,
        turn: Arc::default(),
    };
    let ready = animation.clone();
    let weak = app.as_weak();
    let loader: Arc<Originals> = Arc::new_cyclic(|cache: &std::sync::Weak<Originals>| {
        let cache = cache.clone();
        Originals::with_rgba_buffers(
            128,
            move |id| read_media(root.as_deref(), &source, id, true).map_err(|e| e.to_string()),
            move |id: usize| {
                let cache = cache.clone();
                let ready = ready.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    let Some(cache) = cache.upgrade() else { return };
                    if app.get_session() == session {
                        if cache.cached(id) {
                            app.set_full_decodes(app.get_full_decodes() + 1);
                        }
                        present(&app, &cache, id as i32);
                        ready.start(&app, id as i32);
                    }
                });
            },
            |w, h| Original(SharedPixelBuffer::new(w, h)),
        )
    });
    let cache = loader.clone();
    app.on_cached_original(move |index| index >= 0 && cache.cached(index as usize));

    let weak = app.as_weak();
    let lens = loader.clone();
    app.on_peek(move |index| {
        let app = weak.unwrap();
        if app.get_current() >= 0 {
            return;
        }
        if allow_original(&app, index) && app.get_peek_id() == index {
            lens.request(Some(index as usize), &[]);
            present(&app, &lens, index);
        } else {
            lens.clear();
        }
    });

    let weak = app.as_weak();
    let previous_index = Cell::new(-1);
    app.on_load(move |index| {
        let app = weak.unwrap();
        app.invoke_preload(app.get_day());
        let old = previous_index.replace(index);
        animation.stop();
        app.set_loaded(-1);
        if !allow_original(&app, index) {
            loader.clear();
            app.set_original(Image::default());
            return;
        }

        // Never enumerate the filesystem. Resolve neighbors in Lakomics'
        // selection or post order and exclude hidden and video items.
        let direction = if old >= 0 && index < old { -1 } else { 1 };
        let position = app.get_viewer_position();
        let nearby: Vec<usize> = [1, -1, 2]
            .into_iter()
            .map(|offset| app.invoke_page_index(position + direction * offset))
            .filter(|&id| allow_original(&app, id))
            .map(|id| id as usize)
            .collect();
        loader.request(Some(index as usize), &nearby);
        app.set_original(
            app.get_previews()
                .row_data(index as usize)
                .unwrap_or_default(),
        );
        present(&app, &loader, index);
        animation.start(&app, index);
    });
}
