//! Drive the desktop controls with generated pictures only.
use super::{
    bench::delay,
    drop_preview, media,
    scenario::{capture, press},
    window_state, Trial,
};
use slint::{
    platform::{Key, PointerEventButton, WindowEvent},
    winit_030::winit::event::WindowEvent as Native,
    ComponentHandle, LogicalPosition, LogicalSize, Model,
};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

fn click(app: &Trial, x: f32, y: f32, button: PointerEventButton) {
    let position = LogicalPosition::new(x, y);
    for event in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        app.window().dispatch_event(event);
    }
}

async fn wait(label: &str, ok: impl Fn() -> bool) {
    let start = Instant::now();
    while !ok() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "Waiting for {label}"
        );
        delay(20).await;
    }
}

pub fn run(app: &Trial, folder: PathBuf) {
    fs::create_dir(&folder).unwrap();
    drop_preview::attach(app);
    let app = app.clone_strong();
    slint::spawn_local(async move {
        use PointerEventButton::{Left, Right};
        let app = &app;
        let window = app.window();
        let key = |k| press(app, k);
        let search = |text: &str| {
            window.dispatch_event(WindowEvent::KeyPressed {
                text: Key::Control.into(),
            });
            window.dispatch_event(WindowEvent::KeyPressed { text: "f".into() });
            window.dispatch_event(WindowEvent::KeyReleased { text: "f".into() });
            window.dispatch_event(WindowEvent::KeyReleased {
                text: Key::Control.into(),
            });
            assert!(app.get_searching());
            window.dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        };
        wait("tiles", || app.get_thumb_decodes() >= 83).await;
        search("장면 000");
        key(Key::Return);
        assert_eq!(app.get_total(), 9);
        wait("filtered thumbnails", || {
            app.get_previews().row_data(8).unwrap().size().width > 0
        })
        .await;
        click(app, 275., 180., Right);
        assert_eq!(app.get_menu_index(), 0);
        delay(50).await;
        capture(app, &folder.join("menu.jpg"));
        click(app, 334., 201., Left);
        assert_eq!(app.get_current(), 0);
        wait("image", || app.get_loaded() == 0).await;
        assert!(app.get_strip_visible());
        click(app, 724., 755., Left);
        assert_eq!(app.get_current(), 1);
        wait("next image", || app.get_loaded() == 1).await;
        capture(app, &folder.join("strip.jpg"));
        key(Key::Tab);
        assert!(!app.get_strip_visible());
        key(Key::Escape);
        search("장면 0000");
        key(Key::Return);
        assert_eq!(app.get_total(), 0);
        delay(80).await;
        capture(app, &folder.join("empty.jpg"));
        click(app, 740., 465., Left);
        assert_eq!(app.get_total(), 1008);
        click(app, 610., 42., Left);
        click(app, 773., 42., Left);
        assert!(app.get_favorite() && app.get_oldest());
        assert!(app.get_likes().iter().all(|f| f) && app.get_total() > 0);
        println!(
            "Search, context menu, filmstrip, empty results, reset and combined filters passed"
        );
        search("장면");
        key(Key::F8);
        assert!(app.get_private_mode() && !app.get_searching());
        let sample = folder.canonicalize().unwrap().join("sample.jpg");
        fs::write(&sample, media::PAIRS[0].0).unwrap();
        let drop = Native::DroppedFile(sample);
        drop_preview::event(app, &drop);
        assert!(!app.get_drop_open());
        key(Key::F8);
        drop_preview::event(app, &drop);
        wait("drop preview", || app.get_dropped().size().width > 0).await;
        capture(app, &folder.join("preview.jpg"));
        key(Key::F8);
        assert!(!app.get_drop_open() && app.get_dropped().size().width == 0);
        key(Key::F8);
        app.invoke_scroll_to(app.get_days().row_data(7).unwrap().top + 16.);
        delay(100).await;
        let day = app.get_day();
        window.set_size(LogicalSize::new(960., 600.));
        wait("resize", || app.get_view_width() < 962.).await;
        delay(150).await;
        assert_eq!(app.get_day(), day);
        // Show the library chrome against generated media only.
        app.set_library(true);
        app.set_more(true);
        delay(50).await;
        capture(app, &folder.join("narrow.jpg"));
        let weak = app.as_weak();
        app.on_browse(move |_, _, _, page| weak.unwrap().set_page(page));
        click(app, 168., 534., Left);
        assert_eq!(app.get_page(), 1);
        let size = folder.join("test-window.txt");
        window_state::save(app, &size);
        window.set_size(LogicalSize::new(1060., 650.));
        wait("expand", || app.get_view_width() > 1058.).await;
        window_state::restore_from(app, &size);
        wait("restore", || {
            app.get_view_width() < 962. && app.get_view_height() < 602.
        })
        .await;
        assert!(!app.get_failed());
        fs::write(folder.join("complete.txt"), "Desktop trial completed\n").unwrap();
        app.hide().unwrap();
    })
    .unwrap();
}
