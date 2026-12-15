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
        let point = |x, y| {
            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(x, y),
            })
        };
        point(984., 144.);
        wait_for(app, "muted hover preview", || app.get_frame_number() > 1).await;
        assert!(app.get_hover_video() == 4 && !app.get_sound_on() && app.get_current() == -1);
        capture(app, &folder.join("video-hover.jpg"));
        point(640., 144.);
        wait_for(app, "release hover", || app.get_frame_number() == 0).await;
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
        #[cfg(windows)]
        catalog_clips(app, &folder).await;
        #[cfg(feature = "home-account")]
        catalog_edits(app, &folder).await;
        std::fs::write(folder.join("complete.txt"), "PC trial completed\n").unwrap();
        app.hide().unwrap();
    })
    .unwrap();
}

// The sample gallery routes every clip to one file. Exercise actual page
// queries and switching between two checked paths without using account media.
#[cfg(windows)]
async fn catalog_clips(app: &Trial, folder: &std::path::Path) {
    use std::fs;
    let root = folder.join("clips");
    fs::create_dir(&root).unwrap();
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE assets(id TEXT PRIMARY KEY,title,original_name,content_hash,relative_path,
        thumbnail_relative_path,media_kind,width,height,status,collected_at,import_source,byte_size,
        creator_name,creator_handle,source_published_at,source_url);
        CREATE TABLE asset_likes(asset_id);
        CREATE TABLE video_assets(asset_id,duration_ms,preparation_state);
        CREATE TABLE classification_entries(id,parent_id);
        CREATE TABLE asset_classifications(asset_id,classification_id);",
    )
    .unwrap();
    let exe = std::env::current_exe().unwrap();
    for (i, c) in ['a', 'b'].iter().enumerate() {
        let hash = c.to_string().repeat(64);
        let id = format!("clip{i}");
        let src = exe.with_file_name("gallery-clip.mp4");
        let clip = format!("assets/{}/{hash}.mp4", &hash[..2]);
        let poster = format!("video-media/{id}/poster.webp");
        fs::create_dir_all(root.join(&clip).parent().unwrap()).unwrap();
        fs::create_dir_all(root.join(&poster).parent().unwrap()).unwrap();
        let size = fs::copy(&src, root.join(&clip)).unwrap();
        image::load_from_memory(super::media::PAIRS[i].1)
            .unwrap()
            .save(root.join(&poster))
            .unwrap();
        db.execute(
            "INSERT INTO assets VALUES(?1,?1,?1,?2,?3,?4,'video',1280,720,'normal',
             '2026-10-31','direct',?5,NULL,NULL,NULL,NULL)",
            rusqlite::params![id, hash, clip, poster, size as i64],
        )
        .unwrap();
        db.execute("INSERT INTO video_assets VALUES(?1,4000,'ready')", [id])
            .unwrap();
    }
    drop(db);
    app.invoke_navigate(0);
    app.set_media_filter(2);
    app.set_duration_filter(1);
    super::gallery::library(app, root);
    wait_for(app, "catalog videos", || {
        !app.get_loading()
            && app.get_total() == 2
            && app.get_previews().iter().all(|p| p.size().width > 0)
    })
    .await;
    app.window()
        .dispatch_event(WindowEvent::WindowActiveChanged(true));
    for i in [0, 1] {
        app.invoke_open_at(i);
        wait_for(app, "catalog playback", || app.get_frame_number() > 0).await;
        assert!(!app.get_sound_on() && app.get_current() == i);
    }
    app.invoke_close_viewer();
    assert_eq!(app.get_frame_number(), 0);
    app.set_duration_filter(2);
    app.invoke_browse(Default::default(), false, false, 0);
    wait_for(app, "exclude short videos", || !app.get_loading()).await;
    assert_eq!(app.get_total(), 0);
    println!("Catalog posters, duration filters and video navigation passed");
}

// A fresh directory under the check output is the only writable catalog here.
#[cfg(feature = "home-account")]
async fn catalog_edits(app: &Trial, folder: &std::path::Path) {
    use app_lib::library::{
        models::{
            ClassificationKind, CreateAlbum, CreateClassification, ImportSource, IngestMediaRequest,
        },
        Library,
    };
    let root = folder.join("asset-edits");
    std::fs::create_dir(&root).unwrap();
    let fixture = Library::open(&root).unwrap();
    let album = fixture
        .create_album(CreateAlbum {
            name: "풍경 모음".into(),
            parent_id: None,
        })
        .unwrap();
    for w in [32, 64] {
        let group = fixture
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: format!("Folder {w}"),
                parent_id: None,
            })
            .unwrap();
        let path = root.join(format!("{w}.png"));
        image::RgbImage::from_fn(w, 48, |x, y| image::Rgb([x as u8 * 3, y as u8 * 4, 152]))
            .save(&path)
            .unwrap();
        fixture
            .ingest_media(IngestMediaRequest {
                source_path: path,
                classification_id: Some(group.id),
                source_url: None,
                collected_at: None,
                replace_duplicate_metadata: false,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::Direct,
                import_batch_id: "b6bf2bf7-181e-4455-a5bf-02bdd1116e03".into(),
            })
            .unwrap();
    }
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; SELECT count(*) FROM assets;")
        .unwrap();
    drop(fixture);
    app.set_media_filter(0);
    app.set_duration_filter(0);
    app.set_folder_id(Default::default());
    app.set_folders_ready(false);
    super::gallery::library(app, root.clone());
    wait_for(app, "generated edit gallery", || {
        !app.get_loading() && app.get_total() == 2
    })
    .await;
    app.set_allow_asset_edit(true);
    wait_for(app, "folders", || app.get_folders_ready()).await;
    let folders = || {
        app.get_folders()
            .iter()
            .filter(|f| f.name.starts_with("Folder "))
            .collect::<Vec<_>>()
    };
    let first = folders()[0].id.clone();
    let second = folders()[1].id.clone();
    app.global::<super::IndexTree>()
        .invoke_reorder(second.clone(), first, false);
    wait_for(app, "folder reorder", || !app.get_folder_saving()).await;
    app.set_folders_ready(false);
    app.invoke_request_folders();
    wait_for(app, "folder reload", || app.get_folders_ready()).await;
    assert_eq!(folders()[0].id, second);
    app.set_info_open(true);
    app.invoke_choose(0, false, false);
    wait_for(app, "creator", || app.get_facts_owner() == 0).await;
    delay(270).await;
    let editor = app.global::<super::Metadata>();
    capture(app, &folder.join("creator-panel.jpg"));
    super::desktop_check::click(app, 1250., 174., slint::platform::PointerEventButton::Left);
    delay(90).await;
    assert!(editor.get_editing());
    commit(app, "새 작가");
    press(app, Key::Tab);
    commit(app, "artist");
    press(app, Key::Tab);
    commit(app, "https://example.org/artist");
    capture(app, &folder.join("creator-editor.jpg"));
    press(app, Key::Return);
    wait_for(app, "creator save", || {
        !editor.get_saving() && !app.get_refreshing()
    })
    .await;
    assert!(!editor.get_editing(), "{}", editor.get_error());
    wait_for(app, "creator reload", || {
        app.get_creator_fields()
            .row_data(0)
            .is_some_and(|v| v == "새 작가")
    })
    .await;
    assert_eq!(app.get_creator_fields().row_data(1).unwrap(), "artist");
    assert_eq!(
        app.get_creator_fields().row_data(2).unwrap(),
        "https://example.org/artist"
    );
    app.set_info_open(false);
    delay(230).await;
    app.invoke_select_page();
    let actions = app.global::<super::AssetActions>();
    super::desktop_check::drag_folder(app, (280., 155.), (40., 204.), false).await;
    assert_eq!(actions.get_op(), "album-add");
    wait_for(app, "album picker", || !actions.get_busy()).await;
    assert!(
        actions.get_problem().is_empty(),
        "{}",
        actions.get_problem()
    );
    commit(app, "풍경");
    delay(80).await;
    assert_eq!(actions.get_names().row_count(), 1);
    press(app, Key::DownArrow);
    press(app, Key::Return);
    assert!(!actions.get_choice().is_empty());
    capture(app, &folder.join("album-picker.jpg"));
    press(app, Key::Return);
    wait_for(app, "album membership", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    assert!(actions.get_op().is_empty(), "{}", actions.get_problem());
    let count: i64 = db
        .query_row(
            "SELECT count(*) FROM asset_albums WHERE album_id=?1",
            [album.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 2);
    app.invoke_select_page();
    press(app, Key::Delete);
    delay(70).await;
    assert_eq!(actions.get_op(), "trash");
    capture(app, &folder.join("confirm-trash.jpg"));
    press(app, Key::Escape);
    assert!(actions.get_op().is_empty() && app.get_marked_count() == 2);
    press(app, Key::Delete);
    delay(60).await;
    press(app, Key::Return);
    wait_for(app, "moving both items to trash", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    assert_eq!(app.get_total(), 0, "{}", actions.get_problem());
    assert_eq!(actions.get_undo_ids().row_count(), 2);
    actions.invoke_undo();
    wait_for(app, "undo trash", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    assert_eq!(app.get_total(), 2, "{}", actions.get_problem());
    wait_for(app, "folder targets", || app.get_folders_ready()).await;
    let manager = app.global::<super::Management>();
    super::desktop_check::click(app, 76., 283., slint::platform::PointerEventButton::Right);
    delay(60).await;
    assert_eq!(manager.get_op(), "menu");
    capture(app, &folder.join("folder-menu.jpg"));
    manager.invoke_action("appearance".into());
    delay(60).await;
    capture(app, &folder.join("folder-appearance.jpg"));
    press(app, Key::Escape);
    assert!(manager.get_op().is_empty());
    let transfer = app.global::<super::Transfer>();
    app.invoke_select_page();
    let row = app
        .get_folders()
        .iter()
        .position(|f| f.id == second)
        .unwrap();
    super::desktop_check::drag_folder(app, (280., 155.), (76., 283. + row as f32 * 34.), false)
        .await;
    assert!(transfer.get_open() && transfer.get_count() == 2);
    assert_eq!(transfer.get_key(), second);
    capture(app, &folder.join("folder-drop.jpg"));
    transfer.invoke_confirm();
    wait_for(app, "folder drop", || {
        !transfer.get_saving() && !app.get_loading()
    })
    .await;
    assert!(!transfer.get_open(), "{}", transfer.get_problem());
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM asset_classifications WHERE classification_id=?1",
            [second.as_str()],
            |r| r.get::<_, i32>(0)
        )
        .unwrap(),
        2
    );

    let incoming = root.join("incoming.png");
    image::RgbImage::from_pixel(71, 71, image::Rgb([142, 50, 17]))
        .save(&incoming)
        .unwrap();
    super::drop_preview::event(
        app,
        &slint::winit_030::winit::event::WindowEvent::DroppedFile(incoming.clone()),
    );
    wait_for(app, "import prompt", || {
        transfer.get_open() && !transfer.get_collecting()
    })
    .await;
    capture(app, &folder.join("import-drop.jpg"));
    transfer.invoke_confirm();
    wait_for(app, "file import", || {
        !transfer.get_saving() && !app.get_loading()
    })
    .await;
    assert!(!transfer.get_open(), "{}", transfer.get_problem());
    assert!(incoming.is_file());
    assert_eq!(app.get_total(), 3);
    app.invoke_navigate(2);
    wait_for(app, "album list", || !app.get_places_loading()).await;
    manager.invoke_open(
        true,
        "".into(),
        "".into(),
        "".into(),
        "".into(),
        false,
        false,
        0.,
        0.,
    );
    delay(90).await;
    commit(app, "새 앨범");
    capture(app, &folder.join("album-create.jpg"));
    press(app, Key::Return);
    wait_for(app, "album creation", || {
        !manager.get_saving() && !app.get_places_loading()
    })
    .await;
    assert!(manager.get_op().is_empty(), "{}", manager.get_problem());
    assert!(app
        .get_places()
        .iter()
        .any(|a| a.name == "새 앨범" && a.count == 0));
    println!("Folder drag, file import and empty album creation passed");
    app.set_allow_asset_edit(false);
    println!("Temporary album assignment, Korean destination search and trash cancellation and undo passed");
}
