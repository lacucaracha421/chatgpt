use super::*;
use slint::{
    winit_030::{
        winit::event::{WindowEvent, ElementState, MouseButton},
        EventResult, WinitWindowAccessor,
    },
    PhysicalPosition as Point, PhysicalSize,
};
use std::fs;
slint::slint! {
    #[edition="1.19"]
    export component PetWindow inherits Window {
        title: "Lakomics · 바탕화면 펫";
        no-frame: true; always-on-top: true;
        background: transparent;
        in property <image> sheet;
        in property <int> motion-row;
        in property <int> frame;
        in property <int> side: 192;
        width: side * 1px; height: side * 208px / 192;
        Image {
            width: parent.width; height: parent.height;
            source: root.sheet;
            source-clip-x: root.frame * 192; source-clip-y: root.motion-row * 208;
            source-clip-width: 192; source-clip-height: 208;
        }
        WindowMoveArea {}
    }
}
#[derive(Default)]
struct Gesture {
    last: Cell<Option<Point>>,
    direction: Cell<Option<(u8, Instant)>>,
    wave: Cell<Option<Instant>>,
    moved: Cell<Option<Instant>>,
}
fn position_file() -> Option<PathBuf> {
    prefs().map(|p| p.with_file_name("desktop-pet-position.json"))
}
fn saved() -> Option<Point> {
    let data: serde_json::Value = serde_json::from_slice(&fs::read(position_file()?).ok()?).ok()?;
    Some(Point::new(
        data["x"].as_i64()?.try_into().ok()?,
        data["y"].as_i64()?.try_into().ok()?,
    ))
}
fn store(point: Point) -> JobResult<()> {
    let path = position_file().ok_or("PC 설정 경로 확인 필요")?;
    fs::write(
        path,
        serde_json::json!({"x":point.x,"y":point.y}).to_string(),
    )
    .map_err(|_| "펫 위치 저장 실패".into())
}
pub(super) fn reset_position() -> JobResult<()> {
    let path = position_file().ok_or("PC 설정 경로 확인 필요")?;
    std::fs::write(path, b"null").map_err(|_| "펫 위치 초기화 실패".into())
}

#[cfg(windows)]
fn placement(saved: Option<Point>, size: PhysicalSize, scale: f32) -> Option<Point> {
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{
            MonitorFromPoint, GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONULL,
            MONITOR_DEFAULTTOPRIMARY,
        },
    };
    // Work areas are physical pixels, including negative coordinates on other displays.
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut prior = saved;
    unsafe {
        let mon = prior
            .map(|p| MonitorFromPoint(POINT { x: p.x, y: p.y }, MONITOR_DEFAULTTONULL))
            .filter(|m| !m.is_invalid())
            .unwrap_or_else(|| {
                prior = None;
                MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
            });
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return None;
        }
    }
    let area = info.rcWork;
    let x = (area.right - size.width as i32).max(area.left);
    let y = (area.bottom - size.height as i32).max(area.top);
    let margin = (12. * scale).round() as i32;
    let p = prior.unwrap_or(Point::new(x - margin, y - margin));
    Some(Point::new(p.x.clamp(area.left, x), p.y.clamp(area.top, y)))
}
#[cfg(not(windows))]
fn placement(saved: Option<Point>, _: PhysicalSize, _: f32) -> Option<Point> {
    saved
}

pub(super) struct Overlay {
    window: PetWindow,
    gesture: Rc<Gesture>,
    activity: motion::Activity,
    player: Player,
    fullscreen: bool,
    checked: Option<Instant>,
    visible: bool,
}
impl Overlay {
    pub(super) fn new(app: &Trial, ctrl: &Rc<Controller>) -> JobResult<Self> {
        let window = PetWindow::new().map_err(|_| "펫 창 생성 실패")?;
        let gesture = Rc::new(Gesture::default());
        let g = gesture.clone();
        window.window().on_winit_window_event(move |_, e| {
            match e {
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                } => {
                    g.wave.set(Some(Instant::now()));
                }
                WindowEvent::Moved(p) => {
                    let point = Point::new(p.x, p.y);
                    if let Some(last) = g.last.replace(Some(point)) {
                        if last.x != p.x {
                            g.direction
                                .set(Some((if p.x > last.x { 1 } else { 2 }, Instant::now())));
                        }
                    }
                    g.moved.set(Some(Instant::now()));
                }
                _ => {}
            }
            EventResult::Propagate
        });
        let weak = app.as_weak();
        let owner = Rc::downgrade(ctrl);
        window.window().on_close_requested(move || {
            let weak = weak.clone();
            let owner = owner.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let (Some(app), Some(ctrl)) = (weak.upgrade(), owner.upgrade()) {
                    if ctrl.live() {
                        handle(&app, &ctrl, "toggle");
                    }
                }
            });
            slint::CloseRequestResponse::KeepWindowShown
        });
        Ok(Self {
            window,
            gesture,
            activity: Default::default(),
            player: Default::default(),
            fullscreen: api::fullscreen(),
            checked: None,
            visible: false,
        })
    }
    pub(super) fn row(&self) -> u8 {
        self.window.get_motion_row() as u8
    }
    pub(super) fn size(&self) -> PhysicalSize {
        self.window.window().size()
    }
    fn visible(&mut self, yes: bool) -> JobResult<()> {
        if self.visible == yes {
            return Ok(());
        }
        if yes {
            self.window.show().map_err(|_| "펫 창 표시 실패")?;
            #[cfg(windows)]
            self.window.window().with_winit_window(|w| {
                use slint::winit_030::winit::{
                    platform::windows::WindowExtWindows,
                    raw_window_handle::{HasWindowHandle, RawWindowHandle},
                };
                use windows::Win32::{
                    Foundation::HWND,
                    UI::WindowsAndMessaging::{
                        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
                        WS_EX_TOOLWINDOW,
                    },
                };
                w.set_skip_taskbar(true);
                w.set_undecorated_shadow(false);
                w.set_resizable(false);
                if let Ok(handle) = w.window_handle() {
                    if let RawWindowHandle::Win32(raw) = handle.as_raw() {
                        let hwnd = HWND(raw.hwnd.get() as _);
                        // Winit keeps this HWND alive throughout this callback.
                        unsafe {
                            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                            SetWindowLongPtrW(
                                hwnd,
                                GWL_EXSTYLE,
                                style | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize,
                            );
                        }
                    }
                }
            });
        } else {
            self.window.hide().map_err(|_| "펫 창 숨김 실패")?;
        }
        self.visible = yes;
        Ok(())
    }
    fn place(&self, point: Option<Point>) -> JobResult<()> {
        let w = self.window.window();
        let scale = w.scale_factor();
        let side = self.window.get_side() as f32 * scale;
        let size = PhysicalSize::new(side.round() as u32, (side * 208. / 192.).round() as u32);
        if let Some(p) = placement(point, size, scale) {
            self.gesture.last.set(Some(p));
            w.set_position(p);
            self.gesture.moved.set(Some(Instant::now()));
        }
        Ok(())
    }
    pub(super) fn apply(&mut self, pet: &Pet, reset: bool) -> JobResult<()> {
        let prev = if reset {
            None
        } else {
            self.gesture.last.get().or_else(saved)
        };
        let resized = self.window.get_side() != pet.settings.size as i32;
        let first = self.gesture.last.get().is_none();
        self.window.set_side(pet.settings.size as i32);
        self.window.set_sheet(pet.sheet.clone());
        if first || reset || resized {
            self.place(prev)?;
        }
        self.visible(!self.fullscreen)?;
        if first || reset || resized {
            self.place(prev)?;
        }
        Ok(())
    }
    pub(super) fn tick(&mut self, s: &Settings, now: Instant, reduce: bool, private: bool) {
        if self
            .gesture
            .moved
            .get()
            .is_some_and(|ts| now.saturating_duration_since(ts) >= Duration::from_millis(300))
        {
            self.gesture.moved.set(None);
            if let Some(point) = self.gesture.last.get() {
                let _ = store(point);
            }
        }
        if self
            .checked
            .is_none_or(|ts| now.duration_since(ts) >= Duration::from_secs(1))
        {
            self.checked = Some(now);
            self.fullscreen = api::fullscreen();
        }
        let _ = self.visible(!self.fullscreen && !private);
        if !self.visible {
            return;
        }
        let current = self.activity.row(s.follow_lakomics, now);
        let movement = self
            .gesture
            .direction
            .get()
            .filter(|(_, ts)| now.saturating_duration_since(*ts) < Duration::from_millis(250));
        let greeting =
            current != 7
                && self.gesture.wave.get().is_some_and(|ts| {
                    now.saturating_duration_since(ts) < Duration::from_millis(900)
                });
        let row = movement.map_or(if greeting { 3 } else { current }, |(id, _)| id);
        let frame = self.player.frame(s, row, now, reduce);
        if self.row() != row {
            self.window.set_motion_row(i32::from(row));
        }
        if self.window.get_frame() != frame {
            self.window.set_frame(frame);
        }
    }
}
impl Drop for Overlay {
    fn drop(&mut self) {
        if let Some(point) = self
            .gesture
            .last
            .get()
            .filter(|_| self.gesture.moved.get().is_some())
        {
            let _ = store(point);
        }
        let _ = self.window.hide();
    }
}
