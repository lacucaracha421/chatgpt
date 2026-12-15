//! Exercise the trial's real window without directing input at the desktop.
#[cfg(not(windows))]
pub fn run(_: &super::Trial, _: std::path::PathBuf) {
    panic!("--resume-check requires Windows");
}

#[cfg(windows)]
pub use windows::run;

#[cfg(windows)]
mod windows {
    use super::super::{
        bench::delay,
        scenario::{capture, press},
        Trial,
    };
    use i_slint_core::window::WindowInner;
    use slint::{platform::Key, ComponentHandle, Model, RenderingState, Timer};
    use std::{
        cell::Cell,
        ffi::c_void,
        path::PathBuf,
        rc::Rc,
        time::{Duration, Instant},
    };

    type Hwnd = *mut c_void;
    #[link(name = "user32")]
    extern "system" {
        fn GetActiveWindow() -> Hwnd;
        fn SetActiveWindow(window: Hwnd) -> Hwnd;
        fn SetFocus(window: Hwnd) -> Hwnd;
        fn IsIconic(window: Hwnd) -> i32;
        fn ShowWindow(window: Hwnd, command: i32) -> i32;
    }

    // Keep a second top-level window on the same GUI thread. Windows can then
    // transfer focus within this process while the gallery is minimized.
    slint::slint! {
        #[edition = "1.19"]
        export component FocusSink inherits Window {
            title: "Gallery restore check";
            no-frame: true;
            width: 4px;
            height: 4px;
            background: #1d1d20;
        }
    }

    fn active(app: &Trial) -> bool {
        WindowInner::from_pub(app.window()).active()
    }

    async fn activate_trial(app: &Trial, hwnd: Hwnd) {
        // hwnd was captured while the gallery was the thread's only window.
        // Both calls operate within this thread's input queue.
        unsafe {
            SetActiveWindow(hwnd);
            SetFocus(hwnd);
        }
        wait(app, "gallery activation", || {
            active(app) && unsafe { GetActiveWindow() == hwnd }
        })
        .await;
    }

    async fn wait(app: &Trial, what: &str, ready: impl Fn() -> bool) {
        let start = Instant::now();
        while !ready() {
            assert!(
                !app.get_failed()
                    && !app.get_video_error()
                    && start.elapsed() < Duration::from_secs(5),
                "Waiting for {what} failed"
            );
            delay(16).await;
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Scene {
        PrivateGallery,
        MaskedViewer,
        PausedVideo(i32),
    }

    impl Scene {
        fn matches(self, app: &Trial) -> bool {
            match self {
                Self::PrivateGallery => {
                    app.get_current() == -1
                        && app.get_offset() == 11_520.
                        && app.get_private_mode()
                        && app.get_original().size().width == 0
                        && app.get_video_frame().size().width == 0
                        && app
                            .get_previews()
                            .iter()
                            .chain(app.get_full_images().iter())
                            .all(|i| i.size().width == 0)
                }
                Self::MaskedViewer => {
                    app.get_current() == 2
                        && !app.get_private_mode()
                        && app.get_hidden_item()
                        && app.get_original().size().width == 0
                        && app.get_previews().row_data(2).unwrap().size().width == 0
                        && app.get_full_images().row_data(2).unwrap().size().width == 0
                }
                Self::PausedVideo(frame) => {
                    app.get_current() == 4
                        && !app.get_hidden_item()
                        && app.get_paused()
                        && app.get_frame_number() == frame
                        && app.get_video_frame().size().width == 1280
                }
            }
        }
    }

    async fn minimize(app: &Trial, hwnd: Hwnd, sink: &FocusSink) {
        assert!(active(app));
        app.window().set_minimized(true);
        wait(app, "native minimize and deactivation", || {
            app.window().is_minimized() && !active(app) && unsafe { IsIconic(hwnd) != 0 }
        })
        .await;
        wait(app, "in-process focus transfer", || {
            WindowInner::from_pub(sink.window()).active()
        })
        .await;
    }

    type Pending = Cell<Option<(Hwnd, Scene)>>;

    async fn restore(app: &Trial, hwnd: Hwnd, pending: &Pending, scene: Scene) {
        delay(220).await;
        assert!(scene.matches(app), "Minimized {scene:?}");
        pending.set(Some((hwnd, scene)));
        // Exercise Windows restore on this thread's own window. Slint's
        // set_minimized(false) alone may leave the window inactive.
        unsafe { ShowWindow(hwnd, 9) }; // SW_RESTORE
        app.window().request_redraw();
        wait(app, "restored window", || unsafe { IsIconic(hwnd) == 0 }).await;
        wait(app, "first restored render", || pending.get().is_none()).await;
        activate_trial(app, hwnd).await;
        delay(220).await;
        assert!(scene.matches(app), "Restored {scene:?}");
    }

    pub fn run(app: &Trial, folder: PathBuf) {
        std::fs::create_dir(&folder).expect("supply a new snapshot directory");
        let deadline = app.as_weak();
        Timer::single_shot(Duration::from_secs(30), move || {
            if deadline.upgrade().is_some() {
                panic!("Resume check timed out");
            }
        });

        // Check the model at the first render before presentation. Taking a
        // snapshot here would re-enter the renderer, so capture separately.
        let pending = Rc::new(Pending::default());
        let armed = pending.clone();
        let weak = app.as_weak();
        app.window()
            .set_rendering_notifier(move |state, _| {
                let Some((hwnd, scene)) = armed.get() else {
                    return;
                };
                if matches!(state, RenderingState::AfterRendering) && unsafe { IsIconic(hwnd) == 0 }
                {
                    assert!(scene.matches(&weak.unwrap()), "First rendered {scene:?}");
                    armed.set(None);
                }
            })
            .unwrap();

        let view = app.clone_strong();
        slint::spawn_local(async move {
            let app = &view;
            app.invoke_scroll_to(11_520.);
            wait(app, "active gallery with visible thumbnails", || {
                active(app) && app.get_previews().row_data(321).unwrap().size().width > 0
            })
            .await;
            // GetActiveWindow is local to this GUI thread. Capture the
            // gallery before showing the second window.
            let hwnd = unsafe { GetActiveWindow() };
            assert!(!hwnd.is_null());
            let sink = FocusSink::new().unwrap();
            sink.window().set_position(app.window().position());
            sink.show().unwrap();
            wait(app, "focus sink activation", || {
                WindowInner::from_pub(sink.window()).active() && !active(app)
            })
            .await;
            activate_trial(app, hwnd).await;
            press(app, Key::F8);
            minimize(app, hwnd, &sink).await;
            restore(app, hwnd, &pending, Scene::PrivateGallery).await;
            capture(app, &folder.join("private-gallery.jpg"));
            press(app, Key::F8);
            press(app, Key::UpArrow);
            assert_eq!(app.get_offset(), 11_456.);

            app.invoke_scroll_to(0.);
            app.invoke_open_at(1);
            wait(app, "visible original", || app.get_loaded() == 1).await;
            press(app, Key::RightArrow);
            minimize(app, hwnd, &sink).await;
            restore(app, hwnd, &pending, Scene::MaskedViewer).await;
            capture(app, &folder.join("masked-viewer.jpg"));
            press(app, Key::LeftArrow);
            wait(app, "viewer navigation", || app.get_loaded() == 1).await;
            press(app, Key::Escape);
            assert_eq!(app.get_current(), -1);

            app.invoke_open_at(4);
            wait(app, "playing video", || app.get_frame_number() >= 4).await;
            assert!(!app.get_paused());
            minimize(app, hwnd, &sink).await;
            wait(app, "automatic pause", || app.get_paused()).await;
            let frame = app.get_frame_number();
            restore(app, hwnd, &pending, Scene::PausedVideo(frame)).await;
            capture(app, &folder.join("paused-video.jpg"));
            press(app, Key::Space);
            wait(app, "explicit video resume", || {
                app.get_frame_number() > frame
            })
            .await;
            assert!(!app.get_failed() && !app.get_video_error() && !app.get_paused());
            press(app, Key::Escape);
            sink.hide().unwrap();
            let result = format!(
                "In-process focus transfer, first restored render state and controls passed \
                 for private gallery, masked viewer and video paused at frame {frame}.\n"
            );
            std::fs::write(folder.join("complete.txt"), result).unwrap();
            app.hide().unwrap();
        })
        .unwrap();
    }
}
