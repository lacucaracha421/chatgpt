//! Share the window's single Winit filter between Back and local file previews.
use super::{library, Transfer, Trial};
use slint::{
    winit_030::{
        winit::event::{ElementState, MouseButton, WindowEvent},
        EventResult, WinitWindowAccessor,
    },
    ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer,
};
use std::path::{Path, PathBuf};

enum Preview {
    Image(SharedPixelBuffer<Rgba8Pixel>),
    Video(String),
}

pub(super) fn video_path(path: &Path) -> Option<String> {
    let source = path.to_str()?;
    // Pass a normal local drive path to the player. Never
    // allow Win32 normalization to select another file when removing it.
    #[cfg(windows)]
    let source = {
        let normal = source.strip_prefix(r"\\?\").unwrap_or(source);
        let disk_path = Path::new(normal);
        if !library::local(disk_path) || disk_path.canonicalize().ok()? != path {
            return None;
        }
        normal
    };
    Some(source.to_owned())
}

fn preview(path: &Path) -> Option<Preview> {
    if !library::local(path) {
        return None;
    }
    let path = path.canonicalize().ok()?;
    if !library::local(&path) || !path.is_file() {
        return None;
    }
    #[cfg(windows)]
    if path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["mp4", "webm", "mkv", "mov"]
                .iter()
                .any(|kind| ext.eq_ignore_ascii_case(kind))
        })
    {
        return video_path(&path).map(Preview::Video);
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    use image::ImageFormat::{Jpeg, Png, WebP};
    if !matches!(reader.format(), Some(Jpeg | Png | WebP)) {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let rgba = if img.width() > 2560 || img.height() > 2560 {
        img.thumbnail(2560, 2560).into_rgba8()
    } else {
        img.into_rgba8()
    };
    Some(Preview::Image(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    )))
}

pub fn event(app: &Trial, event: &WindowEvent) -> EventResult {
    #[cfg(feature = "home-account")]
    if app.get_settings_open()
        && app.global::<crate::PcTools>().get_page() == "pet"
        && matches!(
            event,
            WindowEvent::DroppedFile(_)
                | WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
        )
    {
        if let WindowEvent::DroppedFile(path) = event {
            if !app.get_private_mode() {
                app.global::<crate::PcTools>()
                    .invoke_act(format!("import:{}", path.display()).into());
            }
        }
        return EventResult::PreventDefault;
    }
    #[cfg(feature = "home-account")]
    if app.get_settings_open()
        && app.global::<crate::PcTools>().get_page() == "exchange"
        && matches!(
            event,
            WindowEvent::DroppedFile(_)
                | WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
        )
    {
        if let WindowEvent::DroppedFile(path) = event {
            if !app.get_private_mode() && !app.get_safe_only() {
                app.global::<crate::PcTools>()
                    .invoke_act(format!("drop:{}", path.display()).into());
            }
        }
        return EventResult::PreventDefault;
    }
    if app.get_board_open()
        && app.global::<crate::NoteUI>().get_editing()
        && matches!(
            event,
            WindowEvent::DroppedFile(_)
                | WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
        )
    {
        if let WindowEvent::DroppedFile(path) = event {
            crate::note_board::sections::drop_path(app, path);
        }
        return EventResult::PreventDefault;
    }
    if app.global::<crate::LinkVault>().get_opened()
        && matches!(
            event,
            WindowEvent::DroppedFile(_)
                | WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
        )
    {
        if let WindowEvent::DroppedFile(path) = event {
            crate::link_vault::shortcut(app, path);
        }
        return EventResult::PreventDefault;
    }
    // Consume both halves before Slint dispatches them to the hovered widget.
    // Like the PC app, navigate once on release, including over a playing video.
    if let WindowEvent::MouseInput {
        button: MouseButton::Back,
        state,
        ..
    } = event
    {
        if *state == ElementState::Released {
            app.invoke_mouse_back();
        }
        return EventResult::PreventDefault;
    }
    if app.global::<Transfer>().get_exporting()
        && matches!(
            event,
            WindowEvent::DroppedFile(_) | WindowEvent::HoveredFile(_)
        )
    {
        return EventResult::PreventDefault;
    }
    let editor = app.global::<crate::WorkEdit>();
    if editor.get_opened()
        && editor.get_page() == "favorite-cover"
        && matches!(
            event,
            WindowEvent::DroppedFile(_)
                | WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
        )
    {
        if let WindowEvent::DroppedFile(path) = event {
            if editor.get_portrait_manual()
                && !editor.get_busy()
                && !app.get_private_mode()
                && !app.get_safe_only()
            {
                if let Some(path) = path.to_str() {
                    editor.invoke_act("portrait-drop".into(), path.into());
                } else {
                    editor.set_notice("파일 경로 확인 필요".into());
                }
            }
        }
        return EventResult::PreventDefault;
    }
    // Winit emits one event per file for a single Explorer drop.
    if let WindowEvent::DroppedFile(path) = event {
        let transfer = app.global::<Transfer>();
        if transfer.get_collecting() {
            if let Some(file) = path.to_str() {
                transfer.invoke_offer(file.into());
            }
            return EventResult::PreventDefault;
        }
    }
    // A drop over local manga belongs to the manga workflow. The application
    // presents the entire batch before moving a single source directory.
    if app.get_comics_open() {
        let manga = app.global::<crate::Comics>();
        if matches!(
            event,
            WindowEvent::HoveredFileCancelled | WindowEvent::DroppedFile(_)
        ) {
            manga.set_hover_manga(false);
        }
        if manga.get_local_drop()
            && !app.get_settings_open()
            && !app.get_private_mode()
            && !app.get_find_open()
            && !app.get_catalog_error()
        {
            match event {
                WindowEvent::HoveredFile(_) => manga.set_hover_manga(true),
                WindowEvent::DroppedFile(path) => {
                    if let Some(raw) = path.to_str() {
                        manga.invoke_offer_manga(raw.into());
                    } else {
                        manga.set_local_message("원본 경로 확인 필요".into());
                    }
                }
                _ => {}
            }
            return EventResult::PreventDefault;
        }
    }
    // Winit reports one DroppedFile per path. The first opens the confirmation
    // panel, so accept the rest of that batch while its short collection window is open.
    let continued =
        app.global::<Transfer>().get_collecting() && matches!(event, WindowEvent::DroppedFile(_));
    if !app.get_can_drop() && !continued {
        return EventResult::Propagate;
    }
    match event {
        WindowEvent::HoveredFile(_) => app.set_hover_drop(true),
        WindowEvent::HoveredFileCancelled => app.set_hover_drop(false),
        WindowEvent::DroppedFile(path) => {
            if app.get_allow_asset_edit() {
                if let Some(file) = path.to_str() {
                    app.global::<Transfer>().invoke_offer(file.into());
                } else {
                    // Non-Unicode paths can be previewed without a lossy conversion.
                    show(app, path.clone());
                }
            } else {
                show(app, path.clone());
            }
        }
        _ => {}
    }
    EventResult::Propagate
}

pub(super) fn show(app: &Trial, path: PathBuf) {
    app.invoke_begin_drop();
    let epoch = app.get_drop_epoch();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let result = preview(&path);
        let _ = weak.upgrade_in_event_loop(move |app| {
            if !app.get_drop_open() || app.get_drop_epoch() != epoch || app.get_private_mode() {
                return;
            }
            match result {
                Some(Preview::Image(buf)) => app.set_dropped(Image::from_rgba8(buf)),
                Some(Preview::Video(path)) => {
                    app.set_drop_video(true);
                    app.invoke_play_drop_video(path.into());
                }
                None => app.set_drop_error(true),
            }
        });
    });
}

pub fn attach(app: &Trial) {
    let weak = app.as_weak();
    app.window().on_winit_window_event(move |_, e| {
        if matches!(
            e,
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Resized(_)
        ) {
            if let Some(app) = weak.upgrade().filter(|app| app.get_app_zoom() != 100) {
                crate::window_state::schedule_zoom(&app);
            }
        }
        #[cfg(feature = "home-account")]
        if let WindowEvent::Focused(focused) = e {
            crate::background::focus_changed(*focused);
        }
        #[cfg(feature = "home-account")]
        if matches!(
            e,
            WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::Touch(_)
        ) {
            if let Some(app) = weak
                .upgrade()
                .filter(|app| app.get_board_open() && !app.get_private_mode())
            {
                app.global::<crate::Secrets>().invoke_activity();
            }
        }
        if matches!(
            e,
            WindowEvent::HoveredFile(_)
                | WindowEvent::HoveredFileCancelled
                | WindowEvent::DroppedFile(_)
                | WindowEvent::MouseInput {
                    button: MouseButton::Back,
                    ..
                }
        ) {
            if let Some(app) = weak.upgrade() {
                return event(&app, e);
            }
        }
        EventResult::Propagate
    });
}
