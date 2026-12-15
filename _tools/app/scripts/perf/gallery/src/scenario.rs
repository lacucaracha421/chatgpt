use super::Trial;
use slint::{
    platform::{Key, PointerEventButton, WindowEvent},
    ComponentHandle, LogicalPosition, RenderingState, Timer,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(super) fn press(app: &Trial, key: Key) {
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    app.window()
        .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
}

pub(super) fn capture(app: &Trial, file: &Path) {
    let snap = app.window().take_snapshot().unwrap();
    let image =
        image::RgbaImage::from_raw(snap.width(), snap.height(), snap.as_bytes().to_vec()).unwrap();
    image::DynamicImage::ImageRgba8(image)
        .thumbnail(960, 600)
        .to_rgb8()
        .save(file)
        .unwrap();
}

// Drive the same 240 scroll increments as journey.js. This renderer callback
// precedes presentation and is only used to pace the trial.
pub fn run(app: &Trial, folder: PathBuf) {
    std::fs::create_dir(&folder).expect("supply a new snapshot directory");
    let weak = app.as_weak();
    let mut step = 0;
    let mut started = Instant::now();
    app.window()
        .set_rendering_notifier(move |state, _| {
            if !matches!(state, RenderingState::AfterRendering) || step > 240 {
                return;
            }
            let index = step;
            step += 1;
            let handle = weak.clone();
            let target = folder.clone();
            if index == 0 {
                started = Instant::now();
            }
            let start = started;
            slint::invoke_from_event_loop(move || {
                let view = handle.unwrap();
                if index < 240 {
                    view.window().dispatch_event(WindowEvent::PointerScrolled {
                        position: LogicalPosition::new(830., 210.),
                        delta_x: 0.,
                        delta_y: -48.,
                    });
                    assert_eq!(view.get_offset(), (index + 1) as f32 * 48.);
                } else {
                    println!("240 native scroll steps in {:?}", start.elapsed());
                    exercise(&view, target, 0);
                }
            })
            .unwrap();
        })
        .unwrap();
}

fn exercise(app: &Trial, target: PathBuf, step: u32) {
    let handle = app.as_weak();
    Timer::single_shot(Duration::from_millis(300), move || {
        let view = handle.unwrap();
        let dispatch = |event| view.window().dispatch_event(event);
        let position = LogicalPosition::new(830., 210.);
        let button = PointerEventButton::Left;
        match step {
            0 => {
                capture(&view, &target.join("gallery.jpg"));
                dispatch(WindowEvent::PointerMoved { position });
                dispatch(WindowEvent::PointerPressed { position, button });
                dispatch(WindowEvent::PointerReleased { position, button });
                assert_eq!(view.get_selected(), 320);
                press(&view, Key::Return);
            }
            1 => {
                assert_eq!(view.get_current(), 320);
                capture(&view, &target.join("viewer.jpg"));
                dispatch(WindowEvent::KeyPressed {
                    text: Key::Control.into(),
                });
                dispatch(WindowEvent::PointerScrolled {
                    position,
                    delta_x: 0.,
                    delta_y: 120.,
                });
                dispatch(WindowEvent::KeyReleased {
                    text: Key::Control.into(),
                });
                assert!(view.get_zoom() > 1.);
                dispatch(WindowEvent::PointerPressed { position, button });
                dispatch(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(870., 250.),
                });
                dispatch(WindowEvent::PointerReleased {
                    position: LogicalPosition::new(870., 250.),
                    button,
                });
            }
            2 => {
                assert!(view.get_displaced());
                press(&view, Key::RightArrow);
            }
            3 => {
                assert_eq!(view.get_current(), 321);
                assert_eq!(view.get_zoom(), 1.);
                press(&view, Key::Escape);
            }
            _ => {
                assert_eq!(view.get_current(), -1);
                assert_eq!(view.get_offset(), 11520.);
                println!("321 -> zoom -> pan -> 322 -> gallery (offset preserved)");
                view.hide().unwrap();
                return;
            }
        }
        exercise(&view, target, step + 1);
    });
}
