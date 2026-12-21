//! Native desktop companion. The pet has its own lifetime, independent of the main view.
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalRect, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const LABEL: &str = "desktop-pet";
static WATCHING: AtomicBool = AtomicBool::new(false);
type Point = PhysicalPosition<i32>;

/// Creating a WebView2 from a menu or window event handler can deadlock the event loop.
pub(crate) fn request_toggle(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = crate::desktop_pet::toggle(&app) {
            let _ = app.emit("workload://error", error);
        }
    });
}

fn position_file(app: &AppHandle) -> Option<PathBuf> {
    Some(
        app.path()
            .app_config_dir()
            .ok()?
            .join("desktop-pet-position.json"),
    )
}

fn placement(app: &AppHandle, size: LogicalSize<f64>, saved: Option<Point>) -> Option<Point> {
    // A negative coordinate can be valid on a secondary display. If that monitor
    // disappeared, start at the bottom right of the primary work area instead.
    let previous = saved.and_then(|p| {
        app.monitor_from_point(p.x.into(), p.y.into())
            .ok()
            .flatten()
    });
    let saved = saved.filter(|_| previous.is_some());
    let monitor = previous.or_else(|| app.primary_monitor().ok().flatten())?;
    Some(fit(
        monitor.work_area(),
        monitor.scale_factor(),
        size,
        saved,
    ))
}

fn fit(
    area: &PhysicalRect<i32, u32>,
    scale: f64,
    size: LogicalSize<f64>,
    saved: Option<Point>,
) -> Point {
    let pixels = size.to_physical::<u32>(scale);
    let left = area.position.x;
    let top = area.position.y;
    let right = left + area.size.width.saturating_sub(pixels.width) as i32;
    let bottom = top + area.size.height.saturating_sub(pixels.height) as i32;
    let inset = (12.0 * scale).round() as i32;
    let p = saved.unwrap_or(Point::new(right - inset, bottom - inset));
    Point::new(p.x.clamp(left, right), p.y.clamp(top, bottom))
}

/// Called by the serialized settings owner, outside synchronous window event handlers.
pub(crate) fn sync(app: &AppHandle, enabled: bool, size: u32) -> Result<(), String> {
    let existing = app.get_webview_window(LABEL);
    if enabled {
        let width = f64::from(size);
        let size = LogicalSize::new(width, width * 208.0 / 192.0);
        let creating = existing.is_none();
        let (window, point) = if let Some(window) = existing {
            let point = window.outer_position().ok();
            (window, point)
        } else {
            let point = position_file(app)
                .and_then(|path| fs::read(path).ok())
                .and_then(|bytes| serde_json::from_slice(&bytes).ok());
            let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("pet.html".into()))
                .title("Lakomics · 바탕화면 펫")
                .visible(false)
                .focused(false)
                .focusable(false)
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .skip_taskbar(true)
                .always_on_top(true)
                .disable_drag_drop_handler()
                .inner_size(size.width, size.height);
            WATCHING.store(false, Ordering::Release);
            let window = crate::motion::apply_browser_args(builder, app)
                .build()
                .map_err(|_| "바탕화면 펫 창을 열지 못했어요.")?;
            (window, point)
        };
        let placed = placement(app, size, point)
            .map(|p| window.set_position(p))
            .transpose()
            .and_then(|_| window.set_size(size));
        if placed.is_err() {
            if creating {
                let _ = window.destroy();
            }
            return Err("펫의 위치와 크기를 조절하지 못했어요.".into());
        }
    } else if let Some(window) = existing {
        window
            .destroy()
            .map_err(|_| "바탕화면 펫 창을 닫지 못했어요.")?;
    }
    crate::workload::set_pet_menu(app, enabled);
    Ok(())
}

#[cfg(windows)]
pub(crate) fn fullscreen() -> bool {
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE,
        QUNS_RUNNING_D3D_FULL_SCREEN,
    };
    let mut state = 0;
    // SAFETY: the shell writes one QUERY_USER_NOTIFICATION_STATE into our local value.
    let result = unsafe { SHQueryUserNotificationState(&mut state) };
    result == 0
        && matches!(
            state,
            QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
        )
}

#[cfg(not(windows))]
pub(crate) fn fullscreen() -> bool {
    false
}

/// Wait for the sprite to decode before showing the transparent window. A page
/// reload in the same native window must not start another watcher.
#[tauri::command]
pub(crate) async fn desktop_pet_ready(window: WebviewWindow) -> Result<(), String> {
    if window.label() != LABEL {
        return Err("펫 창에서만 사용할 수 있어요.".into());
    }
    if WATCHING.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let mut hidden = fullscreen();
    if !hidden && window.show().is_err() {
        WATCHING.store(false, Ordering::Release);
        return Err("바탕화면 펫을 표시하지 못했어요.".into());
    }
    let app = window.app_handle().clone();
    let path = position_file(&app);
    let (tx, rx) = mpsc::channel();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(p) => {
            let _ = tx.send(Some(*p));
        }
        WindowEvent::Destroyed => {
            let _ = tx.send(None);
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            request_toggle(&app);
        }
        _ => {}
    });
    // Coalesce move events and check the Windows full-screen hint only while the pet exists.
    std::thread::spawn(move || {
        let mut pending = None;
        loop {
            let event = if pending.is_some() {
                rx.recv_timeout(Duration::from_millis(300))
            } else if cfg!(windows) {
                rx.recv_timeout(Duration::from_secs(1))
            } else {
                rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let closed = match event {
                Ok(Some(point)) => {
                    pending = Some(point);
                    continue;
                }
                Err(RecvTimeoutError::Timeout) => false,
                Ok(None) | Err(RecvTimeoutError::Disconnected) => true,
            };
            if let (Some(point), Some(path)) = (pending.take(), path.as_ref()) {
                if let (Some(dir), Ok(bytes)) = (path.parent(), serde_json::to_vec(&point)) {
                    let _ = fs::create_dir_all(dir).and_then(|_| fs::write(path, bytes));
                }
            }
            if closed {
                break;
            }
            let suppress = fullscreen();
            if suppress != hidden {
                let result = if suppress {
                    window.hide()
                } else {
                    window.show()
                };
                if result.is_ok() {
                    hidden = suppress;
                }
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enlarging_the_pet_keeps_it_inside_the_scaled_secondary_screen() {
        let area = PhysicalRect {
            position: Point::new(-1920, 0),
            size: tauri::PhysicalSize::new(1920, 1020),
        };
        let p = fit(
            &area,
            1.5,
            LogicalSize::new(192.0, 208.0),
            Some(Point::new(-160, 840)),
        );
        assert_eq!(p, Point::new(-288, 708));
    }
}
