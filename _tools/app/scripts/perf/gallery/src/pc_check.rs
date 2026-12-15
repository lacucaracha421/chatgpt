//! Check the mixed-media pilot separately from the all-image comparison.
use super::{
    bench::delay,
    scenario::{capture, press},
    Trial,
};
use i_slint_core::input::{InternalKeyEvent, KeyEventType};
use slint::{
    platform::{Key, WindowEvent},
    ComponentHandle, Model, Timer,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

async fn wait_for(app: &Trial, name: &str, ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            !app.get_failed() && !app.get_video_error() && start.elapsed() < Duration::from_secs(6),
            "Could not load {name}"
        );
        delay(16).await;
    }
}

// Replay the same events as the pinned Slint Winit adapter. This exercises
// the widget's composition path without switching the system keyboard.
fn preedit(app: &Trial, text: &str) {
    let end = text.len() as i32;
    app.window()
        .dispatch_event(WindowEvent::internal(InternalKeyEvent {
            event_type: KeyEventType::UpdateComposition,
            preedit_text: text.into(),
            preedit_selection: Some(end..end),
            ..Default::default()
        }));
}

fn commit(app: &Trial, text: &str) {
    let mut event = InternalKeyEvent {
        event_type: KeyEventType::CommitComposition,
        ..Default::default()
    };
    event.key_event.text = text.into();
    app.window().dispatch_event(WindowEvent::internal(event));
}

pub fn run(app: &Trial, folder: PathBuf) {
    std::fs::create_dir(&folder).expect("supply a new snapshot directory");
    let deadline = app.as_weak();
    Timer::single_shot(Duration::from_secs(30), move || {
        if deadline.upgrade().is_some() {
            panic!("PC trial timed out");
        }
    });
    let view = app.clone_strong();
    slint::spawn_local(async move {
        let app = &view;
        let key = |k| press(app, k);
        let title = || app.get_titles().row_data(1).unwrap();
        wait_for(app, "posters", || {
            app.get_previews().row_data(83).unwrap().size().width > 0
        })
        .await;
        assert_eq!(app.get_previews().row_data(2).unwrap().size().width, 0);
        assert_eq!(app.get_thumb_decodes(), 83);
        capture(app, &folder.join("mixed.jpg"));
        app.invoke_open_at(1);
        wait_for(app, "unmasked neighbours", || app.get_full_decodes() >= 3).await;
        assert_eq!(app.get_full_decodes(), 3);
        for i in [2, 4] {
            assert!(!app.invoke_cached_original(i));
        }
        key(Key::RightArrow);
        assert!(app.get_hidden_item());
        assert_eq!(app.get_original().size().width, 0);
        capture(app, &folder.join("masked.jpg"));
        key(Key::LeftArrow);
        key(Key::F8);
        delay(180).await;
        assert!(app.get_private_mode());
        assert!(app.get_previews().iter().all(|i| i.size().width == 0));
        assert!((0..app.get_total()).all(|i| !app.invoke_cached_original(i)));
        key(Key::F8);
        wait_for(app, "revealed original", || app.get_loaded() == 1).await;
        assert_eq!(app.get_previews().row_data(2).unwrap().size().width, 0);
        println!("Masked tile, adjacent preload, hide during load and reveal passed");

        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: "+".into() });
        let zoom = app.get_zoom();
        assert!(zoom > 1.);
        key(Key::F5);
        assert!(title().contains("갱신 1"));
        assert_eq!(app.get_current(), 1);
        assert_eq!(app.get_zoom(), zoom);
        key(Key::F2);
        assert!(app.get_editing());
        preedit(app, "ㅂ");
        preedit(app, "바");
        key(Key::F5);
        assert!(title().contains("갱신 2"));
        commit(app, "바");
        preedit(app, "ㄷ");
        preedit(app, "다");
        capture(app, &folder.join("composing.jpg"));
        commit(app, "다");
        key(Key::Return);
        assert!(!app.get_editing());
        assert_eq!(title(), "바다");
        key(Key::F5);
        key(Key::F2);
        key(Key::Escape);
        assert!(!app.get_editing());
        assert_eq!(app.get_current(), 1);
        assert_eq!(title(), "바다");
        assert_eq!(app.get_zoom(), zoom);
        capture(app, &folder.join("title.jpg"));
        println!("Korean composition replay, refresh, rename, cancel and zoom passed");

        key(Key::Escape);
        // The OS can leave an automation window in the background. Replay
        // activation here so the normal focus-loss pause doesn't stall the clip.
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let sample_has_audio = app.get_has_sound();
        app.invoke_open_at(4);
        wait_for(app, "video", || app.get_frame_number() >= 4).await;
        key(Key::Space);
        let frame = app.get_frame_number();
        assert_eq!(app.get_video_frame().size().width, 1280);
        assert_eq!(app.get_has_sound(), sample_has_audio);
        assert!(!app.get_sound_on());
        assert!(app.get_paused());
        delay(220).await;
        assert_eq!(app.get_frame_number(), frame);
        capture(app, &folder.join("paused.jpg"));
        key(Key::Space);
        // The synthetic clip has 96 frames. Cross its loop boundary in the viewer.
        wait_for(app, "resume and loop", || app.get_frame_number() > 96).await;
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(false));
        delay(110).await;
        assert!(app.get_paused());
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        key(Key::F8);
        assert_eq!(app.get_frame_number(), 0);
        assert_eq!(app.get_video_frame().size().width, 0);
        key(Key::Escape);
        capture(app, &folder.join("private.jpg"));
        key(Key::F8);
        key(Key::Return);
        wait_for(app, "reopen", || app.get_frame_number() > 0).await;
        key(Key::RightArrow);
        wait_for(app, "next image", || app.get_loaded() == 5).await;
        assert_eq!(app.get_frame_number(), 0);
        key(Key::Escape);
        assert_eq!(app.get_current(), -1);
        assert!(!app.get_failed());
        println!("Video playback, pause, resume, loop, privacy, reopen and navigation passed");
        #[cfg(windows)]
        {
            let exe = std::env::current_exe().unwrap();
            let clip = exe.with_file_name("gallery-clip.mp4");
            let file = if clip.is_file() {
                clip
            } else {
                exe.with_file_name("gallery-sound.mp4")
            };
            let dropped = slint::winit_030::winit::event::WindowEvent::DroppedFile(file);
            super::drop_preview::event(app, &dropped);
            wait_for(app, "local video preview", || {
                app.get_drop_video() && app.get_frame_number() > 0
            })
            .await;
            assert!(!app.get_sound_on());
            key(Key::Space);
            assert!(app.get_paused());
            capture(app, &folder.join("dropped-video.jpg"));
            app.invoke_navigate_back();
            assert!(!app.get_drop_open() && !app.get_drop_video() && app.get_frame_number() == 0);
            super::drop_preview::event(app, &dropped);
            wait_for(app, "reopened local video preview", || {
                app.get_frame_number() > 0
            })
            .await;
            key(Key::F8);
            assert!(
                app.get_private_mode()
                    && !app.get_drop_open()
                    && app.get_video_frame().size().width == 0
            );
            key(Key::F8);
            println!("Local video drop, muted playback, pause, Back and privacy passed");
        }
        app.invoke_open_find();
        preedit(app, "호");
        key(Key::Return);
        assert!(app.get_find_open());
        commit(app, "호수");
        wait_for(app, "Korean folder match", || {
            !app.get_find_loading() && app.get_find_rows().row_data(0).is_some_and(|r| r.kind == 2)
        })
        .await;
        key(Key::Return);
        assert_eq!(app.get_folder_id(), "water");
        println!("Korean palette composition and folder navigation passed");
        std::fs::write(folder.join("complete.txt"), "PC trial completed\n").unwrap();
        app.hide().unwrap();
    })
    .unwrap();
}
