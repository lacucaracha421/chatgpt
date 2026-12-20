//! Independent, muted Lite Play surfaces for the two video review cards.
//! Decoders exist only after Play and own at most one frame in transit each.
use crate::{Recovery, Trial};
use slint::{ComponentHandle, Image, Model, Rgba8Pixel, SharedPixelBuffer};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        Arc,
    },
    time::Duration,
};

type Signal = Arc<AtomicU8>;
#[derive(Default)]
struct Players([Option<Signal>; 2]);
impl Drop for Players {
    fn drop(&mut self) {
        for state in self.0.iter().flatten() {
            state.store(0, Ordering::Release);
        }
    }
}
fn set_state(ui: &Recovery, side: usize, value: i32) {
    if side == 0 {
        ui.set_left_play(value);
    } else {
        ui.set_right_play(value);
    }
}
fn display(ui: &Recovery, side: usize, frame: Image, time: &str) {
    if side == 0 {
        ui.set_left_frame(frame);
        ui.set_left_clock(time.into());
    } else {
        ui.set_right_frame(frame);
        ui.set_right_clock(time.into());
    }
}

pub fn attach(app: &Trial, root: Option<PathBuf>) {
    let pair = Rc::new(RefCell::new(Players::default()));
    let (weak, active) = (app.as_weak(), pair.clone());
    let ui = app.global::<Recovery>();
    ui.set_inline_video(true);
    ui.on_stop_pair(move || {
        active.take();
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        for i in 0..2 {
            set_state(&ui, i, 0);
            display(&ui, i, Default::default(), "");
        }
    });
    let weak = app.as_weak();
    ui.on_toggle_side(move |index| {
        let app = weak.unwrap();
        let ui = app.global::<Recovery>();
        if app.get_cleanup_page() != 2
            || app.get_private_mode()
            || app.get_safe_only()
            || app.get_drop_open()
            || ui.get_running()
            || ui.get_loading()
            || !(0..2).contains(&index)
        {
            return;
        }
        let side = index as usize;
        let Some(item) = ui.get_rows().row_data(side) else {
            return;
        };
        let Some(dir) = root.clone() else {
            return;
        };
        let mut active = pair.borrow_mut();
        if let Some(signal) = &active.0[side] {
            match signal.load(Ordering::Acquire) {
                n @ (1 | 2) => {
                    let next = 3 - n;
                    signal.store(next, Ordering::Release);
                    set_state(&ui, side, next.into());
                    return;
                }
                _ => {}
            }
        }
        let signal = Arc::new(AtomicU8::new(1));
        active.0[side] = Some(signal.clone());
        set_state(&ui, side, 1);
        let id = item.key.to_string();
        let view = app.as_weak();
        std::thread::spawn(move || {
            if play(view.clone(), dir, id, side, signal.clone()).is_err() {
                let _ = view.upgrade_in_event_loop(move |app| {
                    if signal.swap(0, Ordering::AcqRel) != 0 {
                        let ui = app.global::<Recovery>();
                        set_state(&ui, side, 0);
                        display(&ui, side, Default::default(), "재생 실패");
                    }
                });
            }
        });
    });
}
fn play(
    view: slint::Weak<Trial>,
    root: PathBuf,
    id: String,
    side: usize,
    signal: Signal,
) -> Result<(), String> {
    let (path, _file) = crate::library::refresh_gallery(&root, &id, false)?
        .and_then(|v| v.video_file())
        .ok_or("video unavailable")?;
    let path = crate::drop_preview::video_path(&path).ok_or("video path unavailable")?;
    if signal.load(Ordering::Acquire) == 0 {
        return Ok(());
    }
    let mut engine = lite_player::EmbeddedPlayer::new()?;
    engine.load_file(std::path::Path::new(&path), true)?;
    let mut paused = false;
    let mut size = None;
    let queued = Arc::new(AtomicBool::new(false));
    loop {
        let mode = signal.load(Ordering::Acquire);
        if mode == 0 {
            break;
        }
        if paused != (mode == 2) {
            paused = mode == 2;
            engine.set_pause(paused);
        }
        if paused {
            std::thread::sleep(Duration::from_millis(35));
            continue;
        }
        if queued.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(8));
            continue;
        }
        if !engine.poll()? {
            engine.wait(Duration::from_millis(15));
            continue;
        }
        let (w, h) = *size.get_or_insert_with(|| engine.surface_size(768));
        let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
        engine.render(w, h, w as usize * 4, pixels.make_mut_bytes())?;
        let clock = crate::details::duration(engine.position_ms().unwrap_or(0).max(0) as u64);
        let (live, pending) = (signal.clone(), queued.clone());
        pending.store(true, Ordering::Release);
        view.upgrade_in_event_loop(move |app| {
            pending.store(false, Ordering::Release);
            if live.load(Ordering::Acquire) != 1
                || app.get_private_mode()
                || app.get_cleanup_page() != 2
            {
                return;
            }
            let ui = app.global::<Recovery>();
            if app.window().is_minimized()
                || !i_slint_core::window::WindowInner::from_pub(app.window()).active()
            {
                live.store(2, Ordering::Release);
                set_state(&ui, side, 2);
            }
            display(&ui, side, Image::from_rgba8(pixels), &clock);
        })
        .map_err(|_| "closed")?;
    }
    engine.stop();
    Ok(())
}
