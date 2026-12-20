//! Viewer metadata is scoped to the current asset and browse session.
use super::{home_notes::Editor, layout::Images, Trial, ViewerActions};
use slint::ComponentHandle;
use std::{path::PathBuf, sync::Arc};

pub fn bind(app: &Trial, items: Images) {
    bind_scrub(app, items.clone());
    app.global::<ViewerActions>()
        .on_poster_path(move |index, path| {
            if let Images::Catalog(rows) = &items {
                if let Some(row) = rows.write().unwrap().get_mut(index as usize) {
                    row.thumbnail = PathBuf::from(path.as_str());
                }
            }
        });
}

fn bind_scrub(app: &Trial, items: Images) {
    use crate::VideoControls;
    use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
    use std::{cell::Cell, io::Read, rc::Rc};

    let weak = app.as_weak();
    let pending = Rc::new(Cell::new(0u64));
    let last = std::cell::RefCell::new(None);
    let ui = app.global::<VideoControls>();
    ui.set_preview(Image::default());
    ui.on_scrub(move |index, ratio| {
        let app = weak.unwrap();
        let path = match &items {
            Images::Catalog(rows)
                if index >= 0 && index == app.get_current() && !app.get_hidden_item() =>
            {
                rows.read()
                    .unwrap()
                    .get(index as usize)
                    .and_then(|row| row.scrub_frame(ratio))
            }
            _ => None,
        };
        if *last.borrow() == path {
            return;
        }
        last.replace(path.clone());
        let version = pending.get() + 1;
        pending.set(version);
        let Some(path) = path else {
            app.global::<VideoControls>().set_preview(Image::default());
            return;
        };
        let session = app.get_session();
        let owner = app.as_weak();
        let generation = Rc::downgrade(&pending);
        slint::spawn_local(async move {
            crate::bench::delay(24).await;
            let current = || generation.upgrade().is_some_and(|n| n.get() == version);
            if !current() {
                return;
            }
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let read = || {
                    let file = crate::library::checked_file(&path).ok()?;
                    let mut bytes = Vec::new();
                    file.take(2 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
                    let mut decoder = image::ImageReader::with_format(
                        std::io::Cursor::new(bytes),
                        image::ImageFormat::WebP,
                    );
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(1920);
                    limits.max_image_height = Some(1920);
                    decoder.limits(limits);
                    let frame = decoder.decode().ok()?.to_rgb8();
                    Some(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
                        frame.as_raw(),
                        frame.width(),
                        frame.height(),
                    ))
                };
                let _ = tx.send(read());
            });
            let frame = rx.await.ok().flatten();
            let Some(app) = owner.upgrade() else {
                return;
            };
            if current()
                && app.get_session() == session
                && !app.get_hidden_item()
                && app.get_current() == index
            {
                app.global::<VideoControls>()
                    .set_preview(frame.map(Image::from_rgb8).unwrap_or_default());
            }
        })
        .unwrap();
    });
}

pub fn attach(
    app: &Trial,
    root: Option<PathBuf>,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
) {
    #[cfg(feature = "home-account")]
    if let Some(root) = root {
        attach_library(app, root, writer);
    }
    #[cfg(not(feature = "home-account"))]
    let _ = (app, root, writer);
}

#[cfg(feature = "home-account")]
fn attach_library(app: &Trial, root: PathBuf, writer: impl Fn() -> Option<Arc<Editor>> + 'static) {
    use super::{asset_actions::editing, library, AssetActions, ViewerLine};
    use slint::{Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, Timer, VecModel};
    use std::{rc::Rc, time::Duration};

    let weak = app.as_weak();
    let db = root.clone();
    let timer = Timer::default();
    let ui = app.global::<ViewerActions>();
    ui.on_read(move |id| {
        timer.stop();
        if id.is_empty() {
            return;
        }
        let weak = weak.clone();
        let db = db.clone();
        let id = id.to_string();
        let session = weak.unwrap().get_session();
        timer.start(
            slint::TimerMode::SingleShot,
            Duration::from_millis(60),
            move || {
                let (weak, db, id) = (weak.clone(), db.clone(), id.clone());
                std::thread::spawn(move || {
                    let Some((connection, _guards)) = library::account_connection(&db) else {
                        return;
                    };
                    let lines = app_lib::library::MemoEditor::viewer_text(&connection, &id);
                    if lines.is_empty() {
                        return;
                    }
                    // Only move owned, thread-safe data across to the UI thread.
                    let _ = weak.upgrade_in_event_loop(move |app| {
                        let i = app.get_current();
                        if session != app.get_session()
                            || i < 0
                            || app.get_loaded() != i
                            || app.get_private_mode()
                            || app.global::<AssetActions>().invoke_asset_id(i).as_str() != id
                        {
                            return;
                        }
                        let ui = app.global::<ViewerActions>();
                        if ui.get_owner().as_str() != id {
                            return;
                        }
                        let rows = lines
                            .into_iter()
                            .map(|line| {
                                let mut row = ViewerLine {
                                    original: line.original.into(),
                                    korean: line.korean.into(),
                                    ..Default::default()
                                };
                                if let Some(b) = line.r#box {
                                    row.left = b.x0 as f32 / 1000.;
                                    row.top = b.y0 as f32 / 1000.;
                                    row.right = b.x1 as f32 / 1000.;
                                    row.bottom = b.y1 as f32 / 1000.;
                                }
                                row
                            })
                            .collect::<Vec<_>>();
                        ui.set_lines(ModelRc::new(VecModel::from(rows)));
                    });
                });
            },
        );
    });

    let weak = app.as_weak();
    let notice = Rc::new(Timer::default());
    ui.on_save_poster(move |ms| {
        let app = weak.unwrap();
        let viewer = app.global::<ViewerActions>();
        let index = app.get_current();
        if ms < 0
            || index < 0
            || viewer.get_saving()
            || app.get_frame_number() <= 0
            || app.get_private_mode()
            || !app.get_allow_asset_edit()
            || app.get_post_mode()
            || app
                .get_video_lengths()
                .row_data(index as usize)
                .is_none_or(|s| s.is_empty())
        {
            return;
        }
        let id = app
            .global::<AssetActions>()
            .invoke_asset_id(index)
            .to_string();
        if id.is_empty() {
            return;
        }
        let root = root.clone();
        let writer = writer();
        let session = app.get_session();
        let weak = weak.clone();
        notice.stop();
        viewer.set_message("썸네일 저장 중".into());
        viewer.set_saving(true);
        let (tx, rx) = futures_channel::oneshot::channel();
        let target = id.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let editor = editing::editor(Some(root.clone()), writer)?;
                editor.inner.set_viewer_poster(&target, ms as u64)?;
                let refresh = || {
                    let item = library::refresh_gallery(&root, &target, false).ok()??;
                    let image = image::load_from_memory(&item.bytes(false).ok()?)
                        .ok()?
                        .into_rgb8();
                    Some((
                        item.thumbnail,
                        SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
                            image.as_raw(),
                            image.width(),
                            image.height(),
                        ),
                    ))
                };
                Ok::<_, &'static str>(refresh())
            })();
            let _ = tx.send(result);
        });
        let notice = notice.clone();
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or(Err("썸네일을 저장하지 못했어요."));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let viewer = app.global::<ViewerActions>();
            viewer.set_saving(false);
            viewer.set_message(Default::default());
            if app.get_session() != session
                || app.global::<AssetActions>().invoke_asset_id(index).as_str() != id
            {
                return;
            }
            let message = match result {
                Ok(Some((path, buffer))) => {
                    viewer.invoke_poster_path(index, path.to_string_lossy().as_ref().into());
                    if !app.get_private_mode() {
                        app.get_previews()
                            .set_row_data(index as usize, Image::from_rgb8(buffer));
                    }
                    "이 프레임을 썸네일로 지정했어요."
                }
                Ok(None) => "썸네일을 저장했어요. 새로 고침해 주세요.",
                Err(reason) => reason,
            };
            if app.get_private_mode() || app.get_current() != index {
                return;
            }
            viewer.set_message(message.into());
            notice.start(
                slint::TimerMode::SingleShot,
                Duration::from_millis(2400),
                move || {
                    if let Some(app) = weak.upgrade() {
                        app.global::<ViewerActions>()
                            .set_message(Default::default());
                    }
                },
            );
        })
        .unwrap();
    });
}
