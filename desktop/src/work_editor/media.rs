//! Reuse gallery eligibility, guarded originals and the existing Windows video player.
use super::*;
use std::{cell::Cell, fs::File, path::Path};

#[derive(Default, Clone)]
pub(super) struct Preview {
    generation: Rc<Cell<usize>>,
    playing: Rc<RefCell<Option<File>>>,
}

enum Media {
    Still(slint::SharedPixelBuffer<slint::Rgba8Pixel>),
    Video(String, File),
}

fn load(root: &Path, id: &str, full: bool) -> Option<Media> {
    let item = crate::library::refresh_gallery(root, id, false).ok()??;
    if full && item.duration_ms.is_some() {
        let (path, guard) = item.video_file()?;
        return Some(Media::Video(path.to_str()?.into(), guard));
    }
    let bytes = item.bytes(full).ok()?;
    Some(Media::Still(crate::works::decode_image(
        &bytes,
        if full { 2048 } else { 178 },
        false,
    )?))
}

impl Preview {
    pub fn clear(&self, app: &Trial) {
        self.generation.set(self.generation.get().wrapping_add(1));
        let ui = app.global::<WorkEdit>();
        if let Some(_guard) = self.playing.borrow_mut().take() {
            app.invoke_play_drop_video(Default::default());
        }
        ui.set_movie(false);
        ui.set_still(Default::default());
        ui.set_preview_error(false);
    }

    pub fn open(&self, app: &Trial, library: &Library, id: String) {
        self.clear(app);
        let Some(root) = library.root.clone() else {
            return;
        };
        let weak = app.as_weak();
        let this = self.clone();
        let generation = this.generation.get();
        let (tx, rx) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(load(&root, &id, true));
        });
        slint::spawn_local(async move {
            let result = rx.await.ok().flatten();
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<WorkEdit>();
            if this.generation.get() != generation
                || app.get_private_mode()
                || app.get_safe_only()
                || !ui.get_opened()
                || ui.get_page() != "asset-detail"
            {
                return;
            }
            match result {
                Some(Media::Still(buf)) => ui.set_still(slint::Image::from_rgba8(buf)),
                Some(Media::Video(path, guard)) => {
                    *this.playing.borrow_mut() = Some(guard);
                    ui.set_movie(true);
                    app.invoke_play_drop_video(path.into());
                }
                None => ui.set_preview_error(true),
            }
        })
        .unwrap();
    }

    pub fn thumbs(&self, app: &Trial, root: Option<std::path::PathBuf>) {
        let Some(root) = root else {
            return;
        };
        let ui = app.global::<WorkEdit>();
        let page = ui.get_page();
        let favorites = matches!(page.as_str(), "favorite-grid" | "favorite-cover");
        if (!favorites && page != "assets") || app.get_safe_only() || app.get_private_mode() {
            return;
        }
        let model = ui.get_items();
        let ids = model
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                if favorites {
                    Some((i, r.hint.to_string(), r.original.to_string()))
                } else {
                    Some((i, r.key.strip_prefix("asset:")?.to_owned(), String::new()))
                }
            })
            .collect::<Vec<_>>();
        let weak = app.as_weak();
        let this = self.clone();
        let generation = this.generation.get().wrapping_add(1);
        this.generation.set(generation);
        slint::spawn_local(async move {
            for chunk in ids.chunks(8) {
                let Some(app) = weak.upgrade() else { return };
                let ui = app.global::<WorkEdit>();
                if this.generation.get() != generation
                    || !ui.get_opened()
                    || ui.get_page() != page
                    || app.get_private_mode()
                    || app.get_safe_only()
                {
                    return;
                }
                let group = chunk.to_vec();
                let folder = root.clone();
                let (tx, rx) = futures_channel::oneshot::channel();
                std::thread::spawn(move || {
                    let covers = if favorites {
                        let ids = group
                            .iter()
                            .map(|(_, id, _)| id.as_str())
                            .filter(|id| !id.is_empty())
                            .collect::<Vec<_>>();
                        crate::library::favorite_images(&folder, &ids).unwrap_or_default()
                    } else {
                        Default::default()
                    };
                    let results = group
                        .into_iter()
                        .filter_map(|(i, id, folder_id)| {
                            if favorites {
                                let fallback;
                                let item = if !id.is_empty() {
                                    covers.get(&id)?
                                } else if !folder_id.is_empty() {
                                    fallback =
                                        crate::library::folder_cover(&folder, folder_id, false)?;
                                    &fallback
                                } else {
                                    return None;
                                };
                                let bytes = item.bytes(false).ok()?;
                                return Some((i, crate::works::decode_image(&bytes, 320, false)?));
                            }
                            match load(&folder, &id, false) {
                                Some(Media::Still(pixels)) => Some((i, pixels)),
                                _ => None,
                            }
                        })
                        .collect::<Vec<_>>();
                    let _ = tx.send(results);
                });
                let Ok(results) = rx.await else { return };
                if this.generation.get() != generation {
                    return;
                }
                for (i, pixels) in results {
                    if let Some(mut item) = model.row_data(i) {
                        item.art = slint::Image::from_rgba8(pixels);
                        model.set_row_data(i, item);
                    }
                }
            }
        })
        .unwrap();
    }
}
