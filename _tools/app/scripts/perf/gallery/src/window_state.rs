//! Interactive trial window size, beside its executable in the ignored target directory.
use super::Trial;
use slint::{CloseRequestResponse, ComponentHandle, LogicalSize};
use std::{env, fs, path::Path};

fn saved_size(path: &Path) -> Option<LogicalSize> {
    let value = fs::read_to_string(path).ok()?;
    let (w, h) = value.trim().split_once(' ')?;
    Some(LogicalSize::new(
        w.parse::<u32>().ok()? as f32,
        h.parse::<u32>().ok()? as f32,
    ))
}

pub fn restore(app: &Trial) {
    let Ok(exe) = env::current_exe() else { return };
    restore_from(app, &exe.with_file_name("gallery-window-size.txt"));
}

pub fn restore_from(app: &Trial, path: &Path) {
    let size = saved_size(path).unwrap_or(LogicalSize::new(1280., 800.));
    #[cfg(windows)]
    let size = if let Some(limit) = work_area() {
        LogicalSize::new(size.width.min(limit.width), size.height.min(limit.height))
    } else {
        size
    };
    app.window().set_size(LogicalSize::new(
        size.width.clamp(960., 7680.),
        size.height.clamp(600., 4320.),
    ));
    // Capture the client size and DPI before the backend hides its native window.
    let path = path.to_owned();
    let weak = app.as_weak();
    app.window().on_close_requested(move || {
        if let Some(app) = weak.upgrade() {
            save(&app, &path);
            if app.global::<super::AssetActions>().get_saving()
                || app.global::<super::Metadata>().get_saving()
                || app.global::<super::Metadata>().get_editing()
                || app.get_folder_saving()
            {
                return CloseRequestResponse::KeepWindowShown;
            }
            let board = app.global::<super::Board>();
            if app.get_board_open() && (board.get_dirty() || board.get_busy()) {
                if !app.get_private_mode() {
                    app.invoke_board_navigate(-2);
                }
                return CloseRequestResponse::KeepWindowShown;
            }
            if app.get_memo_pending() {
                app.invoke_close_memos();
                return CloseRequestResponse::KeepWindowShown;
            }
        }
        CloseRequestResponse::HideWindow
    });
}

pub fn save(app: &Trial, path: &Path) {
    let window = app.window();
    if window.is_minimized() || window.is_maximized() || window.is_fullscreen() {
        return;
    }
    let size = window.size().to_logical(window.scale_factor());
    let _ = fs::write(path, format!("{:.0} {:.0}\n", size.width, size.height));
}

#[cfg(windows)]
pub fn reduced_motion() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            value: *mut std::ffi::c_void,
            flags: u32,
        ) -> i32;
    }
    let mut enabled = 1i32;
    // SPI_GETCLIENTAREAANIMATION writes a BOOL into caller-owned memory.
    unsafe {
        SystemParametersInfoW(0x1042, 0, (&mut enabled as *mut i32).cast(), 0);
    }
    enabled == 0
}

#[cfg(windows)]
fn work_area() -> Option<LogicalSize> {
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut c_void, flags: u32) -> i32;
        fn GetDpiForSystem() -> u32;
        fn AdjustWindowRectExForDpi(
            rect: *mut Rect,
            style: u32,
            menu: i32,
            extended: u32,
            dpi: u32,
        ) -> i32;
    }

    const SPI_GETWORKAREA: u32 = 0x30;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00cf0000;
    let mut area = Rect::default();
    let mut frame = Rect::default();
    // SAFETY: Both query functions fill caller-owned RECTs synchronously. No
    // position is restored, so use the primary work area and system DPI.
    let dpi = unsafe {
        let dpi = GetDpiForSystem();
        if dpi == 0
            || SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut Rect).cast(), 0) == 0
            || AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, 0, 0, dpi) == 0
        {
            return None;
        }
        dpi
    };
    let logical = 96. / dpi as f32;
    Some(LogicalSize::new(
        ((area.right - area.left - (frame.right - frame.left)) as f32 * logical).floor(),
        ((area.bottom - area.top - (frame.bottom - frame.top)) as f32 * logical).floor(),
    ))
}
