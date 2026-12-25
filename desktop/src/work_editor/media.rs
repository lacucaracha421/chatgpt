//! Reuse gallery eligibility, guarded originals and the existing Windows video player.
use super::*;
use std::{cell::Cell, fs::File, path::Path};

#[derive(Default, Clone)]
pub(super) struct Preview {
    generation: Rc<Cell<usize>>,
    playing: Rc<RefCell<Option<File>>>,
    viewed: Rc<RefCell<(usize, String)>>,
}

type Pixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

/// Cut a favorite's picture to the card shape (132:170) at its saved height,
/// so no more than the visible part stays in memory.
fn card(bytes: &[u8], focus: f32, width: u32) -> Option<Pixels> {
    let full = crate::works::decode_image(bytes, 2048, false)?;
    let (w, h) = (full.width(), full.height());
    let image = image::RgbaImage::from_raw(w, h, full.as_bytes().to_vec())?;
    let (cw, ch) = if w * 170 > h * 132 {
        ((h * 132 / 170).max(1), h)
    } else {
        (w, (w * 170 / 132).clamp(1, h))
    };
    let y = ((h - ch) as f32 * focus.clamp(0., 100.) / 100.) as u32;
    let part = image::imageops::crop_imm(&image, (w - cw) / 2, y, cw, ch).to_image();
    let part = if cw > width {
        image::imageops::thumbnail(&part, width, (width * 170 / 132).max(1))
    } else {
        part
    };
    Some(slint::SharedPixelBuffer::clone_from_slice(
        part.as_raw(),
        part.width(),
        part.height(),
    ))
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
        let grid = page == "favorite-grid";
        let favorites = grid || page == "favorite-cover";
        if (!favorites && page != "assets") || app.get_safe_only() || app.get_private_mode() {
            return;
        }
        let model = ui.get_items();
        let ids = model
            .iter()
            .enumerate()
            .filter_map(|(i, r)| {
                if favorites {
                    // A redrawn grid keeps the pictures it already had.
                    (!grid || r.art.size().width == 0)
                        .then(|| (i, r.hint.to_string(), r.original.to_string(), r.focus_y))
                } else {
                    let id = r.key.strip_prefix("asset:")?.to_owned();
                    Some((i, id, String::new(), 0.))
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
                            .map(|(_, id, ..)| id.as_str())
                            .filter(|id| !id.is_empty())
                            .collect::<Vec<_>>();
                        crate::library::favorite_images(&folder, &ids).unwrap_or_default()
                    } else {
                        Default::default()
                    };
                    let results = group
                        .into_iter()
                        .filter_map(|(i, id, folder_id, focus)| {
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
                                if grid {
                                    return Some((i, card(&bytes, focus, 340)?));
                                }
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

    /// Read the larger portrait, the works' covers and a few assets for the profile panel.
    pub fn profile(
        &self,
        app: &Trial,
        root: Option<std::path::PathBuf>,
        view: Option<super::links::View>,
    ) {
        let (Some(root), Some(view)) = (root, view) else {
            return;
        };
        if app.get_safe_only() || app.get_private_mode() {
            return;
        }
        let hub = app.global::<crate::FavoriteHub>();
        let mark = format!("{}|{}|{}", view.key, view.cover, view.focus);
        let turn = {
            let mut viewed = self.viewed.borrow_mut();
            viewed.0 = viewed.0.wrapping_add(1);
            if viewed.1 != mark {
                viewed.1 = mark;
                hub.set_portrait(Default::default());
                hub.set_shots(Default::default());
                hub.set_shot_slots(0);
            }
            viewed.0
        };
        enum Part {
            Portrait(Pixels),
            Covers(Vec<(String, Pixels)>),
            Shots(Vec<Pixels>),
        }
        let view = std::sync::Arc::new(view);
        for part in 0..3 {
            let (tx, rx) = futures_channel::oneshot::channel();
            let (root, view) = (root.clone(), view.clone());
            std::thread::spawn(move || {
                let found = match part {
                    0 => (|| {
                        let item = if view.cover.is_empty() {
                            crate::library::folder_cover(&root, view.folder.clone(), false)?
                        } else {
                            crate::library::favorite_images(&root, &[&view.cover])
                                .ok()?
                                .remove(&view.cover)?
                        };
                        card(&item.bytes(true).ok()?, view.focus, 672).map(Part::Portrait)
                    })(),
                    1 => Some(Part::Covers(
                        view.works
                            .iter()
                            .filter_map(|id| {
                                Some((id.clone(), crate::works::decode(Some(&root), id, 220)?))
                            })
                            .collect(),
                    )),
                    _ => Some(Part::Shots(
                        crate::library::character_images(&root, &view.series, &view.key, 8)
                            .iter()
                            .filter_map(|item| {
                                crate::works::decode_image(&item.bytes(false).ok()?, 240, false)
                            })
                            .collect(),
                    )),
                };
                let _ = tx.send(found);
            });
            let (weak, viewed) = (app.as_weak(), self.viewed.clone());
            slint::spawn_local(async move {
                let Some(found) = rx.await.ok().flatten() else {
                    return;
                };
                let Some(app) = weak.upgrade() else { return };
                let hub = app.global::<crate::FavoriteHub>();
                if viewed.borrow().0 != turn || !hub.get_browsing() || app.get_private_mode() {
                    return;
                }
                match found {
                    Part::Portrait(p) => hub.set_portrait(slint::Image::from_rgba8(p)),
                    Part::Covers(covers) => {
                        let works = hub.get_works();
                        for (i, mut w) in works.iter().enumerate() {
                            if let Some((_, p)) = covers.iter().find(|(id, _)| w.key == *id) {
                                w.art = slint::Image::from_rgba8(p.clone());
                                works.set_row_data(i, w);
                            }
                        }
                    }
                    Part::Shots(shots) => {
                        hub.set_shot_slots(shots.len() as i32);
                        let shots = shots.into_iter().map(slint::Image::from_rgba8);
                        hub.set_shots(ModelRc::new(VecModel::from(shots.collect::<Vec<_>>())));
                    }
                }
            })
            .unwrap();
        }
    }
}
