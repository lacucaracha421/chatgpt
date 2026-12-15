//! Keep layout metadata for the full gallery but decoded thumbnails only near the viewport.
use super::{layout::Windows, library::Item, media, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicI32, AtomicUsize, Ordering},
        mpsc, Arc,
    },
};

const PER_DAY: usize = 28;
type Catalog = Option<Arc<Vec<Item>>>;

fn hidden(app: &Trial, id: i32) -> bool {
    app.get_private_mode() || id == app.get_masked_index()
}

fn allow_original(app: &Trial, id: i32) -> bool {
    (0..app.get_total()).contains(&id) && !hidden(app, id) && id != app.get_video_index()
}

fn decode(
    root: Option<&Path>,
    catalog: Option<&[Item]>,
    id: usize,
    original: bool,
) -> image::ImageResult<SharedPixelBuffer<Rgb8Pixel>> {
    let kind = if original { "asset" } else { "thumbnail" };
    let data;
    let bytes = if let Some(items) = catalog {
        data = items[id].bytes(original)?;
        &data[..]
    } else if let Some(root) = root {
        data = std::fs::read(root.join(format!("{kind}-{id}.jpg")))?;
        &data[..]
    } else {
        let (full, thumb) = media::PAIRS[id % PER_DAY];
        if original {
            full
        } else {
            thumb
        }
    };
    let rgb = image::load_from_memory(bytes)?.into_rgb8();
    Ok(SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

pub fn attach(app: &Trial, root: Option<PathBuf>, catalog: Catalog, windows: Windows) {
    let count = app.get_total() as usize;
    let ranges = windows.clone();
    let thumbs = catalog.clone();
    let pixels = VecModel::from(vec![Image::default(); count]);
    app.set_previews(ModelRc::from(Rc::new(pixels)));
    let (send, receive) = mpsc::channel::<(usize, usize)>();
    let current_day = Arc::new(AtomicI32::new(0));
    let latest = current_day.clone();
    let visibility = Arc::new(AtomicUsize::new(0));
    let generation = visibility.clone();
    let weak = app.as_weak();
    let directory = root.clone();
    std::thread::spawn(move || {
        let mut seen = vec![false; count];
        let mut unique = 0;
        let mut decoded = 0;
        for (epoch, id) in receive {
            if generation.load(Ordering::Relaxed) != epoch
                || !ranges[latest.load(Ordering::Relaxed) as usize].contains(&id)
            {
                continue;
            }
            let result = decode(
                directory.as_deref(),
                thumbs.as_deref().map(Vec::as_slice),
                id,
                false,
            );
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
            let active = latest.clone();
            let visible = ranges.clone();
            let valid = generation.clone();
            if weak
                .upgrade_in_event_loop(move |app| {
                    if valid.load(Ordering::Relaxed) != epoch || hidden(&app, id as i32) {
                        return;
                    }
                    app.set_unique_thumbs(unique);
                    app.set_thumb_decodes(decoded);
                    if visible[active.load(Ordering::Relaxed) as usize].contains(&id) {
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
    let previous = Cell::new((0..0, 0));
    let weak = app.as_weak();
    let active_day = current_day.clone();
    let active_epoch = visibility.clone();
    app.on_preload(move |day| {
        let app = weak.unwrap();
        let next = windows[day as usize].clone();
        let epoch = active_epoch.load(Ordering::Relaxed);
        let (old, previous_epoch) = previous.replace((next.clone(), epoch));
        active_day.store(day, Ordering::Relaxed);
        let model = app.get_previews();
        for id in old.clone().filter(|id| !next.contains(id)) {
            model.set_row_data(id, Image::default());
        }
        for id in next {
            if hidden(&app, id as i32) {
                model.set_row_data(id, Image::default());
            } else if !old.contains(&id)
                || (epoch != previous_epoch && model.row_data(id).unwrap().size().width == 0)
            {
                let _ = send.send((epoch, id));
            }
        }
    });
    app.invoke_preload(0);

    attach_viewer(app, root, catalog);
    let weak = app.as_weak();
    app.on_privacy_changed(move |_| {
        let app = weak.unwrap();
        // The UI has already switched modes. Invalidate queued work even if
        // the user hides and reveals the same image before its decode finishes.
        visibility.fetch_add(1, Ordering::Relaxed);
        app.invoke_preload(current_day.load(Ordering::Relaxed));
        app.invoke_load(app.get_current());
    });
}

// Use the desktop viewer's order: current, next, previous and two more ahead.
// Keep image handles on the UI thread and release them when they leave the window.
fn attach_viewer(app: &Trial, root: Option<PathBuf>, catalog: Catalog) {
    app.set_full_images(ModelRc::from(Rc::new(VecModel::from(vec![
        Image::default();
        app.get_total()
            as usize
    ]))));
    let (send, receive) = mpsc::channel::<(usize, usize)>();
    let weak = app.as_weak();
    let latest = Arc::new(AtomicUsize::new(0));
    let active = latest.clone();
    std::thread::spawn(move || {
        for (epoch, id) in receive {
            if active.load(Ordering::Relaxed) != epoch {
                continue;
            }
            let result = decode(
                root.as_deref(),
                catalog.as_deref().map(Vec::as_slice),
                id,
                true,
            );
            if active.load(Ordering::Relaxed) != epoch {
                continue;
            }
            let valid = active.clone();
            if weak
                .upgrade_in_event_loop(move |app| {
                    if valid.load(Ordering::Relaxed) != epoch || !allow_original(&app, id as i32) {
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
    let cached = Cell::new(Vec::<usize>::new());
    let previous_index = Cell::new(-1);
    app.on_load(move |index| {
        let app = weak.unwrap();
        let epoch = latest.fetch_add(1, Ordering::Relaxed) + 1;
        let old = previous_index.replace(index);
        let direction = if old >= 0 && index < old { -1 } else { 1 };
        let show = allow_original(&app, index);
        let wanted: Vec<_> = [0, 1, -1, 2, 3]
            .into_iter()
            .map(|offset| index + direction * offset)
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
