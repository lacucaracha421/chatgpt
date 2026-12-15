//! Keep layout metadata for the full gallery but decoded thumbnails only near the viewport.
use super::{
    layout::{Images, Windows},
    media, Trial,
};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc,
    },
};

const PER_DAY: usize = 28;

fn hidden(app: &Trial, id: i32) -> bool {
    app.get_private_mode() || id == app.get_masked_index()
}

fn allow_original(app: &Trial, id: i32) -> bool {
    (0..app.get_total()).contains(&id) && !hidden(app, id) && id != app.get_video_index()
}

pub(super) fn decode(
    root: Option<&Path>,
    source: &Images,
    id: usize,
    original: bool,
) -> image::ImageResult<SharedPixelBuffer<Rgb8Pixel>> {
    let kind = if original { "asset" } else { "thumbnail" };
    let data;
    let bytes = match source {
        Images::Catalog(items) => {
            data = items[id].bytes(original)?;
            &data[..]
        }
        Images::Sample(ids) => {
            let id = ids[id];
            if let Some(root) = root {
                data = std::fs::read(root.join(format!("{kind}-{id}.jpg")))?;
                &data[..]
            } else {
                let (full, thumb) = media::PAIRS[id % PER_DAY];
                if original {
                    full
                } else {
                    thumb
                }
            }
        }
    };
    let rgb = image::load_from_memory(bytes)?.into_rgb8();
    Ok(SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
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
    let wanted: Arc<Vec<AtomicBool>> = Arc::new(
        app.get_previews()
            .iter()
            .map(|image| AtomicBool::new(image.size().width > 0))
            .collect(),
    );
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
            if generation.load(Ordering::Relaxed) != epoch || !current[id].load(Ordering::Relaxed) {
                continue;
            }
            let result = decode(directory.as_deref(), &thumbs, id, false);
            if generation.load(Ordering::Relaxed) != epoch {
                continue;
            }
            if result.is_ok() {
                decoded += 1;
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
                    if current[id].load(Ordering::Relaxed) {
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
        for (id, flag) in wanted.iter().enumerate() {
            let strip = neighbors.contains(&(id as i32));
            let need = (strip || next.contains(&id)) && !hidden(&app, id as i32);
            if need != flag.swap(need, Ordering::Relaxed) {
                if need {
                    let _ = send.send((epoch, id));
                } else {
                    model.set_row_data(id, Image::default());
                }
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

// Use the desktop viewer's order: current, next, previous and two more ahead.
// Keep image handles on the UI thread and release them when they leave the window.
fn attach_viewer(app: &Trial, root: Option<PathBuf>, source: Images, session: i32) {
    app.set_full_images(ModelRc::from(Rc::new(VecModel::from(vec![
        Image::default();
        app.get_total()
            as usize
    ]))));
    let life = Arc::new(());
    let running = Arc::downgrade(&life);
    let (send, receive) = mpsc::channel::<(usize, usize)>();
    let weak = app.as_weak();
    let latest = Arc::new(AtomicUsize::new(0));
    let active = latest.clone();
    std::thread::spawn(move || {
        for (epoch, id) in receive {
            if running.strong_count() == 0 {
                break;
            }
            if active.load(Ordering::Relaxed) != epoch {
                continue;
            }
            let result = decode(root.as_deref(), &source, id, true);
            if active.load(Ordering::Relaxed) != epoch {
                continue;
            }
            let valid = active.clone();
            if weak
                .upgrade_in_event_loop(move |app| {
                    if app.get_session() != session
                        || valid.load(Ordering::Relaxed) != epoch
                        || !allow_original(&app, id as i32)
                    {
                        return;
                    }
                    // The lens shares the original decoder, but never the viewer's
                    // selection or its neighbor cache.
                    if app.get_current() < 0 {
                        if app.get_peek_id() == id as i32 {
                            match result {
                                Ok(buffer) => app.set_peek_image(Image::from_rgb8(buffer)),
                                Err(_) => app.invoke_cancel_peek(),
                            }
                        }
                        return;
                    }
                    match result {
                        Ok(buffer) => {
                            let image = Image::from_rgb8(buffer);
                            app.get_full_images().set_row_data(id, image.clone());
                            app.set_full_decodes(app.get_full_decodes() + 1);
                            let current = app.get_current();
                            if id == current as usize {
                                app.set_original(image);
                                app.set_loaded(current);
                            }
                        }
                        Err(_) => app.set_failed(true),
                    }
                })
                .is_err()
            {
                break;
            }
        }
    });
    let weak = app.as_weak();
    let peek_latest = latest.clone();
    let peek_send = send.clone();
    app.on_peek(move |index| {
        let app = weak.unwrap();
        if app.get_current() >= 0 {
            return;
        }
        let epoch = peek_latest.fetch_add(1, Ordering::Relaxed) + 1;
        if allow_original(&app, index) && app.get_peek_id() == index {
            let _ = peek_send.send((epoch, index as usize));
        }
    });
    let weak = app.as_weak();
    let cached = Cell::new(Vec::<usize>::new());
    let previous_index = Cell::new(-1);
    app.on_load(move |index| {
        let app = weak.unwrap();
        let _keep = &life;
        app.invoke_preload(app.get_day());
        let epoch = latest.fetch_add(1, Ordering::Relaxed) + 1;
        let old = previous_index.replace(index);
        let direction = if old >= 0 && index < old { -1 } else { 1 };
        let show = allow_original(&app, index);
        let position = app.get_viewer_position();
        let wanted: Vec<_> = [0, 1, -1, 2, 3]
            .into_iter()
            .map(|offset| app.invoke_page_index(position + direction * offset))
            .filter(|&id| show && allow_original(&app, id))
            .map(|id| id as usize)
            .collect();
        let images = app.get_full_images();
        for id in cached.take() {
            if !wanted.contains(&id) {
                images.set_row_data(id, Image::default());
            }
        }
        app.set_loaded(-1);
        if !show {
            app.set_original(Image::default());
            return;
        }
        let id = index as usize;
        let current = images.row_data(id).unwrap();
        if current.size().width > 0 {
            app.set_original(current);
            app.set_loaded(index);
        } else {
            app.set_original(app.get_previews().row_data(id).unwrap_or_default());
        }
        for &id in &wanted {
            if images.row_data(id).unwrap().size().width == 0 {
                let _ = send.send((epoch, id));
            }
        }
        cached.set(wanted);
    });
}
