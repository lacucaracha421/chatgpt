//! Source URL preview for the artist hub. Only load example thumbnails while open.
use super::{ArtistHub, Hub, Trial};
use crate::{library, ArtistSource};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedPixelBuffer, VecModel};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

pub(super) fn present(app: &Trial, data: Option<&Hub>) {
    let ui = app.global::<ArtistHub>();
    ui.set_source_rows(Default::default());
    ui.set_source_info(Default::default());
    ui.set_source_token(Default::default());
    #[cfg(feature = "home-account")]
    if let Some((hub, plan)) = data.and_then(|h| Some((h, h.source_preview.as_ref()?))) {
        ui.set_source_info(
            format!(
                "기존 작가 {}명   ·   새 작가 {}명   ·   핸들 없음 {}장",
                plan.existing_artists, plan.new_artists, plan.without_handle
            )
            .into(),
        );
        ui.set_source_token(hub.source_token.as_str().into());
        let mut rows = Vec::new();
        for site in &plan.sites {
            rows.push(ArtistSource {
                kind: "site".into(),
                title: site.host.as_str().into(),
                target: if site.method == "auto" {
                    format!("자동 연결 가능 {}장", site.fillable).into()
                } else {
                    "직접 지정".into()
                },
                count: site.asset_count as i32,
                ..Default::default()
            });
        }
        for (index, group) in plan.groups.iter().enumerate() {
            rows.push(ArtistSource {
                kind: if group.target_id.is_some() {
                    "known"
                } else {
                    "new"
                }
                .into(),
                title: format!("@{}", group.handle).into(),
                target: group
                    .target_label
                    .as_ref()
                    .unwrap_or(&group.handle)
                    .as_str()
                    .into(),
                count: group.asset_count as i32,
                // Keep the desktop preview's sample budget but list every target.
                samples: if index < 100 {
                    ModelRc::new(VecModel::from(
                        group
                            .sample_asset_ids
                            .iter()
                            .map(|id| id.as_str().into())
                            .collect::<Vec<_>>(),
                    ))
                } else {
                    Default::default()
                },
                ..Default::default()
            });
        }
        ui.set_source_rows(ModelRc::new(VecModel::from(rows)));
        if ui.get_dialog() == "source" {
            ui.invoke_source_samples(true);
        }
    }
    #[cfg(not(feature = "home-account"))]
    let _ = data;
}

fn sample(root: &Path, id: &str) -> Option<SharedPixelBuffer<slint::Rgb8Pixel>> {
    let item = library::refresh_gallery(root, id, false).ok()??;
    let rgb = image::load_from_memory(&item.bytes(false).ok()?)
        .ok()?
        .thumbnail(80, 80)
        .into_rgb8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
    ))
}

pub(super) fn attach(app: &Trial, path: Option<PathBuf>) {
    let weak = app.as_weak();
    let generation = Arc::new(AtomicUsize::new(0));
    app.global::<ArtistHub>().on_source_samples(move |open| {
        let job = generation.fetch_add(1, Ordering::Relaxed) + 1;
        let Some(root) = path.clone() else {
            return;
        };
        let app = weak.unwrap();
        if !open || app.get_area() != 1 || app.get_private_mode() || app.get_safe_only() {
            return;
        }
        let ui = app.global::<ArtistHub>();
        let requests: Vec<_> = ui
            .get_source_rows()
            .iter()
            .enumerate()
            .filter(|(_, r)| r.samples.row_count() > 0 && r.covers.row_count() == 0)
            .map(|(i, r)| {
                (
                    i,
                    r.samples.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
                )
            })
            .collect();
        if requests.is_empty() {
            return;
        }
        let generation = generation.clone();
        let weak = app.as_weak();
        std::thread::spawn(move || {
            for (i, ids) in requests {
                let mut covers = Vec::new();
                for id in ids {
                    if generation.load(Ordering::Relaxed) != job {
                        return;
                    }
                    if let Some(image) = sample(&root, &id) {
                        covers.push(image);
                    }
                }
                if covers.is_empty() {
                    continue;
                }
                let active = generation.clone();
                let _ = weak.upgrade_in_event_loop(move |app| {
                    let ui = app.global::<ArtistHub>();
                    if active.load(Ordering::Relaxed) != job
                        || app.get_area() != 1
                        || app.get_private_mode()
                        || app.get_safe_only()
                        || ui.get_dialog() != "source"
                    {
                        return;
                    }
                    let rows = ui.get_source_rows();
                    if let Some(mut row) = rows.row_data(i) {
                        row.covers = ModelRc::new(VecModel::from(
                            covers.into_iter().map(Image::from_rgb8).collect::<Vec<_>>(),
                        ));
                        rows.set_row_data(i, row);
                    }
                });
            }
        });
    });
}
