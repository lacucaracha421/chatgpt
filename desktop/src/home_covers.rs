//! Home's month and agenda share a small set of UI-thread images. The worker
//! resolves library covers and calendar artwork on their respective backends.
use super::{works, Trial};
use slint::{ComponentHandle, Image, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

#[derive(Default)]
struct Covers {
    root: Option<PathBuf>,
    requested: HashSet<String>,
    images: HashMap<String, Image>,
    slots: HashMap<String, Vec<(ModelRc<Image>, usize)>>,
    cancelled: Arc<AtomicBool>,
}

thread_local! {
    static MONTH: RefCell<Covers> = RefCell::default();
}

// Replacing the selected date rebuilds both day models. Reattach their
// images synchronously and keep the worker if the same works are visible.
pub fn load(app: &Trial, root: Option<&Path>) {
    let view = app.get_month_view();
    let visible = !app.get_private_mode();
    let mut requested = HashSet::new();
    let mut queue = Vec::new();
    if visible {
        // Decode the selected panel's covers first on a new month.
        let selected = view.days.row_data(view.selected_slot as usize);
        for day in selected.into_iter().chain(view.days.iter()) {
            for row in day.release_rows.iter() {
                if !row.work_id.is_empty() && requested.insert(row.work_id.to_string()) {
                    let art = (row.wished && root.is_some())
                        .then(|| (row.provider.to_string(), row.art.to_string()));
                    queue.push((row.work_id.to_string(), art));
                }
            }
        }
    }
    let job = MONTH.with_borrow_mut(|cache| {
        if requested.is_empty() {
            cache.cancelled.store(true, Ordering::Relaxed);
            *cache = Covers::default();
            return None;
        }
        let changed = cache.root.as_deref() != root || requested != cache.requested;
        if changed {
            cache.cancelled.store(true, Ordering::Relaxed);
            cache.cancelled = Arc::default();
            if cache.root.as_deref() != root {
                cache.images.clear();
            }
            cache.root = root.map(Path::to_owned);
            cache.images.retain(|id, _| requested.contains(id));
            cache.requested = requested;
            queue.retain(|(id, _)| !cache.images.contains_key(id));
        }
        cache.slots.clear();
        let mut models = HashMap::new();
        for rows in [&view.days, &view.events] {
            for (i, mut day) in rows.iter().enumerate() {
                if day.release_count == 0 {
                    continue;
                }
                let covers = models.entry(day.date.clone()).or_insert_with(|| {
                    let images: Vec<_> = day
                        .release_rows
                        .iter()
                        .map(|r| {
                            cache
                                .images
                                .get(r.work_id.as_str())
                                .cloned()
                                .unwrap_or_default()
                        })
                        .collect();
                    let model = ModelRc::from(Rc::new(VecModel::from(images)));
                    for (slot, row) in day.release_rows.iter().enumerate() {
                        if !cache.images.contains_key(row.work_id.as_str()) {
                            cache
                                .slots
                                .entry(row.work_id.to_string())
                                .or_default()
                                .push((model.clone(), slot));
                        }
                    }
                    model
                });
                day.covers = covers.clone();
                rows.set_row_data(i, day);
            }
        }
        (changed && !queue.is_empty()).then(|| (cache.root.clone(), cache.cancelled.clone()))
    });
    let Some((root, cancelled)) = job else { return };
    let weak = app.as_weak();
    // Rapid month navigation should never start a queue of obsolete reads.
    slint::Timer::single_shot(Duration::from_millis(60), move || {
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        std::thread::spawn(move || {
            // Slow remote posters must not hold up the local covers.
            queue.sort_by_key(|(_, art)| art.is_some());
            for (id, art) in queue {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                let image = match art {
                    None => works::decode(root.as_deref(), &id, 128),
                    #[cfg(feature = "home-account")]
                    Some((provider, key)) => {
                        app_lib::library::MemoEditor::pc_release_cover(&provider, &key)
                            .and_then(|b| works::decode_image(&b, 128, false))
                    }
                    #[cfg(not(feature = "home-account"))]
                    Some(_) => None,
                };
                let Some(pixels) = image else { continue };
                let stale = cancelled.clone();
                if weak
                    .upgrade_in_event_loop(move |app| {
                        if stale.load(Ordering::Relaxed) || app.get_private_mode() {
                            return;
                        }
                        let image = Image::from_rgba8(pixels);
                        let slots = MONTH.with_borrow_mut(|cache| {
                            let slots = cache.slots.remove(&id).unwrap_or_default();
                            cache.images.insert(id, image.clone());
                            slots
                        });
                        for (covers, slot) in slots {
                            covers.set_row_data(slot, image.clone());
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    });
}
