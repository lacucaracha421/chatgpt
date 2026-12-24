//! Keep layout metadata for the full gallery but decoded thumbnails only near the viewport.
use super::{
    layout::{Images, Windows},
    media, thumb_cache, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::Cell,
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Condvar, Mutex, OnceLock,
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
    let mut key = None;
    if !original {
        if let Images::Catalog(items) = source {
            let items = items.read().unwrap();
            if items[id].preparation != 0 {
                return Ok(SharedPixelBuffer::new(1, 1));
            }
            if let Some(ready) = thumb_cache::get(&items[id].thumbnail) {
                return Ok(ready);
            }
            key = Some(items[id].thumbnail.clone());
        }
    }
    let bytes = read_media(root, source, id, original)?;
    let rgb = image::load_from_memory(&bytes)?.into_rgb8();
    let pixels = SharedPixelBuffer::clone_from_slice(rgb.as_raw(), rgb.width(), rgb.height());
    if let Some(path) = key {
        thumb_cache::put(&path, &pixels);
    }
    Ok(pixels)
}

// Leave half of the logical processors to the interface and other programs.
fn decoders() -> usize {
    static COUNT: OnceLock<usize> = OnceLock::new();
    *COUNT.get_or_init(|| {
        std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(2, 6))
    })
}

type Job = Box<dyn FnOnce() + Send>;

/// Grid thumbnails share a few long-lived threads. Every scroll replaces the
/// waiting work, so the tiles in view never queue behind ones already passed.
struct Pool {
    jobs: Mutex<VecDeque<Job>>,
    wake: Condvar,
}

impl Pool {
    fn shared() -> &'static Self {
        static POOL: OnceLock<Pool> = OnceLock::new();
        static START: std::sync::Once = std::sync::Once::new();
        let pool = POOL.get_or_init(|| Pool {
            jobs: Mutex::default(),
            wake: Condvar::new(),
        });
        START.call_once(|| {
            for _ in 0..decoders() {
                std::thread::spawn(|| loop {
                    let mut jobs = pool_jobs(pool);
                    let job = loop {
                        if let Some(job) = jobs.pop_front() {
                            break job;
                        }
                        jobs = pool.wake.wait(jobs).unwrap_or_else(|e| e.into_inner());
                    };
                    drop(jobs);
                    // One damaged picture must not take a decoder away for good.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                });
            }
        });
        pool
    }

    fn replace(&self, jobs: Vec<Job>) {
        *pool_jobs(self) = jobs.into();
        self.wake.notify_all();
    }

    fn push(&self, job: Job) {
        pool_jobs(self).push_back(job);
        self.wake.notify_one();
    }
}

fn pool_jobs(pool: &Pool) -> std::sync::MutexGuard<'_, VecDeque<Job>> {
    pool.jobs.lock().unwrap_or_else(|e| e.into_inner())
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
        let workers: Vec<_> = (1..ids.len().min(decoders())).map(|_| scope.spawn(&run)).collect();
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
    let have: HashSet<_> = app
        .get_previews()
        .iter()
        .enumerate()
        .filter_map(|(i, image)| (image.size().width > 0).then_some(i))
        .collect();
    let seen = Arc::new(Mutex::new(have.clone()));
    let wanted = Arc::new(Mutex::new(have));
    let visibility = Arc::new(AtomicUsize::new(0));
    let generation_for_ui = visibility.clone();
    let decoded = Arc::new(AtomicUsize::new(0));
    // A scroll can ask again for a tile that is already being decoded.
    let busy = Arc::new(Mutex::new(HashSet::<(usize, usize)>::new()));
    let task: Rc<dyn Fn(usize, usize) -> Job> = {
        let weak = app.as_weak();
        let directory = root.clone();
        let active = Arc::downgrade(&wanted);
        let (generation, seen) = (visibility.clone(), seen.clone());
        Rc::new(move |epoch, id| {
            let (weak, directory, thumbs) = (weak.clone(), directory.clone(), thumbs.clone());
            let (active, generation) = (active.clone(), generation.clone());
            let (seen, decoded, busy) = (seen.clone(), decoded.clone(), busy.clone());
            Box::new(move || {
                let Some(current) = active.upgrade() else {
                    return;
                };
                if generation.load(Ordering::Relaxed) != epoch
                    || !current.lock().unwrap().contains(&id)
                    || !busy.lock().unwrap().insert((epoch, id))
                {
                    return;
                }
                let result = decode(directory.as_deref(), &thumbs, id, false);
                if result.is_ok() {
                    decoded.fetch_add(1, Ordering::Relaxed);
                    seen.lock().unwrap().insert(id);
                }
                let _ = weak.upgrade_in_event_loop(move |app| {
                    busy.lock().unwrap().remove(&(epoch, id));
                    if app.get_session() != session
                        || generation.load(Ordering::Relaxed) != epoch
                        || hidden(&app, id as i32)
                    {
                        return;
                    }
                    app.set_unique_thumbs(seen.lock().unwrap().len() as i32);
                    app.set_thumb_decodes(decoded.load(Ordering::Relaxed) as i32);
                    if current.lock().unwrap().contains(&id) {
                        match result {
                            Ok(buffer) => app
                                .get_previews()
                                .set_row_data(id, Image::from_rgb8(buffer)),
                            Err(_) => app.set_failed(true),
                        }
                    }
                });
            })
        })
    };
    let weak = app.as_weak();
    // Refresh only this tile. A whole-page reload would drop the current
    // selection and repeatedly disturb the scroll position on large imports.
    if let Images::Catalog(rows) = &source {
        let (items, wanted, task, visibility) = (
            rows.clone(),
            wanted.clone(),
            task.clone(),
            visibility.clone(),
        );
        let owner = app.as_weak();
        app.on_video_prepared(move |id, state, path| {
            let app = owner.unwrap();
            thumb_cache::remove(Path::new(path.as_str()));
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
                Pool::shared().push(task(visibility.load(Ordering::Relaxed), index));
            }
        });
    }
    let pictures = source.clone();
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
        // Start with the tiles in view, continue below, then fill in above.
        let first = app.get_days().row_data(day as usize).map_or(0, |group| {
            let y = app.get_offset() - group.top;
            let above = group.tiles.iter().take_while(|t| t.top + t.h < y).count();
            group.first as usize + above
        });
        let (above, below): (Vec<_>, Vec<_>) = next.partition(|&id| id < first);
        // Visit only the old and new windows, even far into a long gallery.
        let order = neighbors
            .into_iter()
            .map(|id| id as usize)
            .chain(below)
            .chain(above.into_iter().rev())
            .filter(|&id| !hidden(&app, id as i32))
            .collect::<Vec<_>>();
        let needed: HashSet<_> = order.iter().copied().collect();
        let old = std::mem::replace(&mut *wanted.lock().unwrap(), needed.clone());
        for id in old.difference(&needed) {
            model.set_row_data(*id, Image::default());
        }
        let blank = |id: &usize| model.row_data(*id).is_some_and(|p| p.size().width == 0);
        let mut jobs = Vec::new();
        for id in order.into_iter().filter(blank) {
            // A tile seen a moment ago returns in this same frame.
            let ready = match &pictures {
                Images::Catalog(items) => items
                    .read()
                    .unwrap()
                    .get(id)
                    .filter(|item| item.preparation == 0)
                    .and_then(|item| thumb_cache::get(&item.thumbnail)),
                Images::Sample(_) => None,
            };
            if let Some(pixels) = ready {
                seen.lock().unwrap().insert(id);
                model.set_row_data(id, Image::from_rgb8(pixels));
            } else {
                jobs.push(task(epoch, id));
            }
        }
        app.set_unique_thumbs(seen.lock().unwrap().len() as i32);
        Pool::shared().replace(jobs);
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
            thumb_cache::clear();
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
