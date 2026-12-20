//! Viewer metadata is scoped to the current asset and browse session.
use super::{home_notes::Editor, layout::Images, Trial, ViewerActions};
use slint::ComponentHandle;
use std::{path::PathBuf, sync::Arc};

#[cfg(feature = "home-account")]
pub(crate) mod text;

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
    use super::{asset_actions::editing, library, AssetActions};
    use slint::{Image, Model, Rgb8Pixel, SharedPixelBuffer, Timer};
    use std::{rc::Rc, time::Duration};

    let writer = Rc::new(writer);
    let current = writer.clone();
    text::bind(app, root.clone(), move |app| {
        if !app.get_server_enabled() || !app.get_server_ready() || !app.get_allow_asset_edit() {
            return None;
        }
        let owner = current()?;
        Some(Box::new(move |id| owner.inner.refresh_viewer_text(id)))
    });

    let ui = app.global::<ViewerActions>();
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
            let result = rx.await.unwrap_or(Err("썸네일 저장 실패"));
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
                    "현재 프레임을 썸네일로 지정 완료"
                }
                Ok(None) => "썸네일 저장 완료 · 새로고침 필요",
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
