use super::*;
use slint::{
    winit_030::{
        winit::event::{ElementState, MouseButton, WindowEvent},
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
        in property <length> bounce-y: 0px;
        in property <float> squash-x: 1.0;
        in property <float> squash-y: 1.0;
        width: side * 1px; height: side * 208px / 192;
        Image {
            width: parent.width * root.squash-x;
            height: parent.height * root.squash-y;
            x: (parent.width - self.width) / 2;
            y: parent.height - self.height + root.bounce-y;
            source: root.sheet;
            image-fit: fill;
            source-clip-x: root.frame * 192; source-clip-y: root.motion-row * 208;
            source-clip-width: 192; source-clip-height: 208;
        }
        WindowMoveArea {}
    }
}
const HOLD_DELAY: Duration = Duration::from_millis(180);
const DOUBLE_CLICK: Duration = Duration::from_millis(380);
const JUMP_DURATION: Duration = Duration::from_millis(840);
const SHAKE_WINDOW: Duration = Duration::from_millis(280);
const DIZZY_DURATION: Duration = Duration::from_millis(1220);
const LAND_DURATION: Duration = Duration::from_millis(280);
const IDLE_GAPS_SECS: [u64; 4] = [18, 23, 21, 26];

/// Returns (offset_y_px, squash_x, squash_y) for the drop landing bounce.
fn landing_bounce(elapsed: Duration, scale: f32) -> (f32, f32, f32) {
    let t = elapsed.as_secs_f32() / LAND_DURATION.as_secs_f32();
    if !(0.0..1.0).contains(&t) {
        return (0.0, 1.0, 1.0);
    }
    let lerp = |a: f32, b: f32, u: f32| a + (b - a) * u;
    let (y, sx, sy) = if t < 0.20 {
        let u = t / 0.20;
        (lerp(0.0, 2.0, u), lerp(1.0, 1.09, u), lerp(1.0, 0.89, u))
    } else if t < 0.48 {
        let u = (t - 0.20) / 0.28;
        (lerp(2.0, -7.0, u), lerp(1.09, 0.96, u), lerp(0.89, 1.04, u))
    } else if t < 0.75 {
        let u = (t - 0.48) / 0.27;
        (lerp(-7.0, 1.0, u), lerp(0.96, 1.03, u), lerp(1.04, 0.97, u))
    } else {
        let u = (t - 0.75) / 0.25;
        (lerp(1.0, 0.0, u), lerp(1.03, 1.0, u), lerp(0.97, 1.0, u))
    };
    (y * scale, sx, sy)
}

#[cfg(windows)]
fn primary_button_down() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
    }
    // Windows modal move loops can swallow winit's MouseInput(Released).
    // SAFETY: VK_LBUTTON (1) is a scalar virtual key code.
    unsafe { GetAsyncKeyState(1) < 0 }
}

#[cfg(not(windows))]
fn primary_button_down() -> bool {
    true
}

#[derive(Default)]
struct Gesture {
    last: Cell<Option<Point>>,
    direction: Cell<Option<(u8, Instant)>>,
    hold_row: Cell<u8>,
    pressed_at: Cell<Option<Instant>>,
    last_tap_at: Cell<Option<Instant>>,
    dragging: Cell<bool>,
    wave: Cell<Option<Instant>>,
    jump_until: Cell<Option<Instant>>,
    flip_count: Cell<u8>,
    last_flip_at: Cell<Option<Instant>>,
    dizzy_until: Cell<Option<Instant>>,
    land_at: Cell<Option<Instant>>,
    moved: Cell<Option<Instant>>,
}
impl Gesture {
    fn hold_row(&self) -> u8 {
        if self.hold_row.get() == 2 {
            2
        } else {
            1
        }
    }
    fn note_flip(&self, prev: u8, next: u8, now: Instant) {
        if prev == next || (prev != 1 && prev != 2) {
            return;
        }
        let rapid = self
            .last_flip_at
            .get()
            .is_some_and(|ts| now.saturating_duration_since(ts) <= SHAKE_WINDOW);
        let flips = if rapid {
            self.flip_count.get().saturating_add(1)
        } else {
            1
        };
        self.last_flip_at.set(Some(now));
        self.flip_count.set(flips);
        if flips >= 3 {
            self.dizzy_until.set(Some(now + DIZZY_DURATION));
            self.flip_count.set(0);
        }
    }
    fn release(&self, now: Instant) {
        if let Some(ts) = self.pressed_at.replace(None) {
            let held =
                self.dragging.replace(false) || now.saturating_duration_since(ts) >= HOLD_DELAY;
            if held {
                self.wave.set(None);
                self.direction.set(None);
                self.last_tap_at.set(None);
                self.land_at.set(Some(now));
            }
            self.flip_count.set(0);
            self.last_flip_at.set(None);
        }
    }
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
            GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONULL,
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
    idle_since: Option<Instant>,
    idle_step: usize,
    idle_action: Option<(u8, Instant)>,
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
                    let now = Instant::now();
                    let double_tap = g
                        .last_tap_at
                        .get()
                        .is_some_and(|ts| now.saturating_duration_since(ts) <= DOUBLE_CLICK);
                    g.pressed_at.set(Some(now));
                    g.dragging.set(false);
                    g.land_at.set(None);
                    g.flip_count.set(0);
                    g.last_flip_at.set(None);
                    if double_tap {
                        g.last_tap_at.set(None);
                        g.wave.set(None);
                        g.jump_until.set(Some(now + JUMP_DURATION));
                    } else {
                        g.last_tap_at.set(Some(now));
                        g.wave.set(Some(now));
                    }
                }
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                } => {
                    g.release(Instant::now());
                }
                WindowEvent::Moved(p) => {
                    let point = Point::new(p.x, p.y);
                    let now = Instant::now();
                    if let Some(last) = g.last.replace(Some(point)) {
                        if last.x != p.x {
                            let row = if p.x > last.x { 1 } else { 2 };
                            let prev = g.hold_row.replace(row);
                            g.direction.set(Some((row, now)));
                            if g.pressed_at.get().is_some() {
                                g.dragging.set(true);
                                g.note_flip(prev, row, now);
                            }
                        } else if last.y != p.y && g.pressed_at.get().is_some() {
                            g.dragging.set(true);
                            g.direction.set(Some((g.hold_row(), now)));
                        }
                    }
                    g.moved.set(Some(now));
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
            idle_since: None,
            idle_step: 0,
            idle_action: None,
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
    /// Keeps the pet out of the taskbar and Alt+Tab. The native window can appear
    /// after `show` returns, and winit may rewrite the style, so each tick checks it.
    fn unlist(&self) {
        #[cfg(windows)]
        self.window.window().with_winit_window(|w| {
            use slint::winit_030::winit::{
                platform::windows::WindowExtWindows,
                raw_window_handle::{HasWindowHandle, RawWindowHandle},
            };
            use windows::Win32::{
                Foundation::HWND,
                UI::WindowsAndMessaging::{
                    GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_APPWINDOW,
                    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
                },
            };
            let Ok(handle) = w.window_handle() else {
                return;
            };
            let RawWindowHandle::Win32(raw) = handle.as_raw() else {
                return;
            };
            let hwnd = HWND(raw.hwnd.get() as _);
            let wanted = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
            let listed = WS_EX_APPWINDOW.0 as isize;
            // Winit keeps this HWND alive throughout this callback.
            let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
            if style & (wanted | listed) == wanted {
                return;
            }
            w.set_undecorated_shadow(false);
            w.set_resizable(false);
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (style | wanted) & !listed);
            }
            // Last: this removes the button the shell may already have added.
            w.set_skip_taskbar(true);
        });
    }
    fn visible(&mut self, yes: bool) -> JobResult<()> {
        if self.visible == yes {
            return Ok(());
        }
        if yes {
            self.window.show().map_err(|_| "펫 창 표시 실패")?;
            self.unlist();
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
            self.gesture.pressed_at.set(None);
            self.gesture.dragging.set(false);
            self.gesture.land_at.set(None);
            self.idle_since = None;
            self.idle_action = None;
            return;
        }
        self.unlist();
        let mut holding = false;
        if let Some(ts) = self.gesture.pressed_at.get() {
            if !primary_button_down() {
                self.gesture.release(now);
            } else if self.gesture.dragging.get() || now.saturating_duration_since(ts) >= HOLD_DELAY
            {
                holding = true;
            }
        }
        let dizzy = self.gesture.dizzy_until.get().is_some_and(|until| {
            if now < until {
                true
            } else {
                self.gesture.dizzy_until.set(None);
                false
            }
        });
        let jumping = self.gesture.jump_until.get().is_some_and(|until| {
            if now < until {
                true
            } else {
                self.gesture.jump_until.set(None);
                false
            }
        });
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
        let base_row = if dizzy {
            Some(5)
        } else if holding {
            Some(
                self.gesture
                    .direction
                    .get()
                    .map_or(self.gesture.hold_row(), |(id, _)| id),
            )
        } else if jumping {
            Some(4)
        } else {
            movement
                .map(|(id, _)| id)
                .or(greeting.then_some(3))
                .or((current != 0).then_some(current))
        };
        let row = if let Some(active) = base_row {
            self.idle_since = None;
            self.idle_action = None;
            active
        } else if reduce {
            self.idle_since = None;
            self.idle_action = None;
            0
        } else if let Some((id, until)) = self.idle_action {
            if now < until {
                id
            } else {
                self.idle_action = None;
                self.idle_since = Some(now);
                0
            }
        } else {
            let since = *self.idle_since.get_or_insert(now);
            let wait = Duration::from_secs(IDLE_GAPS_SECS[self.idle_step % IDLE_GAPS_SECS.len()]);
            if now.saturating_duration_since(since) >= wait {
                self.idle_step = self.idle_step.wrapping_add(1);
                let (id, span) = if self.idle_step % 2 == 0 {
                    (4, JUMP_DURATION)
                } else {
                    (6, Duration::from_millis(1010))
                };
                self.idle_action = Some((id, now + span));
                id
            } else {
                0
            }
        };
        let (by, sx, sy) = if reduce {
            self.gesture.land_at.set(None);
            (0.0, 1.0, 1.0)
        } else if let Some(ts) = self.gesture.land_at.get() {
            let elapsed = now.saturating_duration_since(ts);
            if elapsed >= LAND_DURATION {
                self.gesture.land_at.set(None);
                (0.0, 1.0, 1.0)
            } else {
                landing_bounce(elapsed, self.window.get_side() as f32 / 192.0)
            }
        } else {
            (0.0, 1.0, 1.0)
        };
        if (self.window.get_bounce_y() - by).abs() > 0.05 {
            self.window.set_bounce_y(by);
        }
        if (self.window.get_squash_x() - sx).abs() > 0.002 {
            self.window.set_squash_x(sx);
        }
        if (self.window.get_squash_y() - sy).abs() > 0.002 {
            self.window.set_squash_y(sy);
        }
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
