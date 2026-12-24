//! Check the mixed-media pilot separately from the all-image comparison.
#[cfg(feature = "home-account")]
mod classification;
#[cfg(feature = "home-account")]
mod manga;
#[cfg(feature = "home-account")]
mod tools;
#[cfg(feature = "home-account")]
mod work_editor;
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
#[cfg(feature = "home-account")]
use work_editor::work_editor_check;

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

fn compare_videos() -> bool {
    cfg!(all(windows, feature = "home-account"))
        && std::env::var_os("LAKOMICS_COMPARE_VIDEOS").is_some()
}

pub fn run(app: &Trial, folder: PathBuf) {
    std::fs::create_dir(&folder).expect("supply a new snapshot directory");
    let deadline = app.as_weak();
    Timer::single_shot(
        Duration::from_secs(
            if compare_videos() || std::env::var_os("LAKOMICS_CHECK_RUNTIME_PYTHON").is_some() {
                185
            } else if std::env::var("LAKOMICS_CHECK_TOOLS").is_ok_and(|case| case == "upkeep") {
                115
            } else {
                55
            },
        ),
        move || {
            if deadline.upgrade().is_some() {
                panic!("PC trial timed out");
            }
        },
    );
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
        #[cfg(feature = "home-account")]
        if let Ok(case) = std::env::var("LAKOMICS_CHECK_TOOLS") {
            tools::check(app, &folder, &case).await;
            std::fs::write(folder.join("complete.txt"), "PC trial completed\n").unwrap();
            app.hide().unwrap();
            return;
        }
        #[cfg(feature = "home-account")]
        if std::env::var_os("LAKOMICS_CHECK_CLASSIFICATION").is_some()
            || std::env::var_os("LAKOMICS_CHECK_WORKS").is_some()
            || std::env::var_os("LAKOMICS_CHECK_ARTISTS").is_some()
        {
            catalog_edits(app, &folder).await;
            std::fs::write(folder.join("complete.txt"), "PC trial completed\n").unwrap();
            app.hide().unwrap();
            return;
        }
        #[cfg(feature = "home-account")]
        if std::env::var_os("LAKOMICS_CHECK_MANGA_EDITS").is_some() {
            manga::run(app, &folder).await;
            std::fs::write(folder.join("complete.txt"), "PC trial completed\n").unwrap();
            app.hide().unwrap();
            return;
        }
        #[cfg(feature = "home-account")]
        if std::env::var_os("LAKOMICS_CHECK_RELEASES").is_some() {
            release_latency(app, &folder).await;
            std::fs::write(folder.join("complete.txt"), "Release check completed\n").unwrap();
            app.hide().unwrap();
            return;
        }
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
        wait_for(app, "asset grid layout", || app.get_grid_settled()).await;
        delay(80).await;
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let sample_has_audio = app.get_has_sound();
        let point = |x, y| {
            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(x, y),
            })
        };
        let (x, y, w, h) = super::desktop_check::first_day_tile(app, 4);
        point(x + w / 2., y + h / 2.);
        wait_for(app, "muted hover preview", || app.get_frame_number() > 1).await;
        assert!(app.get_hover_video() == 4 && !app.get_sound_on() && app.get_current() == -1);
        capture(app, &folder.join("video-hover.jpg"));
        point(app.get_sidebar_width() + 40., 144.);
        wait_for(app, "release hover", || app.get_frame_number() == 0).await;
        app.invoke_open_at(4);
        app.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        wait_for(app, "video", || app.get_frame_number() >= 4).await;
        key(Key::Space);
        let frame = app.get_frame_number();
        assert_eq!(app.get_video_frame().size().width, 1280);
        assert_eq!(app.get_has_sound(), sample_has_audio);
        assert!(!app.get_sound_on());
        assert!(app.get_paused());
        delay(220).await;
        assert_eq!(app.get_frame_number(), frame);
        #[cfg(windows)]
        {
            let controls = app.global::<super::VideoControls>();
            wait_for(app, "video duration", || controls.get_duration_ms() > 1800).await;
            controls.invoke_set_volume(35);
            assert_eq!(controls.get_volume(), 35);
            assert!(!app.get_sound_on());
            // The paused viewer places its controls directly above the filmstrip.
            super::desktop_check::click(app, 488., 584., slint::platform::PointerEventButton::Left);
            wait_for(app, "paused seek", || {
                app.get_frame_number() > frame && (controls.get_position_ms() - 1500).abs() < 200
            })
            .await;
            assert!(app.get_paused());
        }
        capture(app, &folder.join("paused.jpg"));
        key(Key::Space);
        assert!(!app.get_paused(), "resume from paused seek");
        // The synthetic clip has 96 frames. Cross its loop boundary in the viewer.
        wait_for(app, "resume and loop", || app.get_frame_number() > 96).await;
        #[cfg(windows)]
        {
            let viewer = app.global::<super::ViewerActions>();
            assert!(viewer.invoke_playback_ms(viewer.get_software_ms()) >= 0);
            let controls = app.global::<super::VideoControls>();
            controls.invoke_expand(true);
            wait_for(app, "fullscreen", || app.window().is_fullscreen()).await;
            delay(200).await;
            key(Key::Escape);
            assert!(!app.window().is_fullscreen() && app.get_current() == 4);
            delay(200).await;
            // Window mode changes can deactivate the non-foreground test window.
            // Exercise resume on return, even if the OS kept that window active.
            app.window()
                .dispatch_event(WindowEvent::WindowActiveChanged(true));
            app.set_paused(true);
            delay(100).await;
            let restored = app.get_frame_number();
            key(Key::Space);
            wait_for(app, "playback after fullscreen", || {
                !app.get_paused() && app.get_frame_number() > restored + 2
            })
            .await;
        }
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
        app.invoke_go_to_position(5);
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
    db.execute_batch(
        "INSERT INTO classification_entries VALUES ('clips',NULL);
         INSERT INTO asset_classifications SELECT id,'clips' FROM assets;",
    )
    .unwrap();
    drop(db);
    app.invoke_navigate(0);
    app.set_media_filter(2);
    app.set_duration_filter(1);
    super::gallery::library(app, root.clone());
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

    // Hold only this generated catalog. A failed folder read must leave
    // navigation usable and F5 must retry the same folder after release.
    let lock = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    lock.execute_batch("BEGIN EXCLUSIVE").unwrap();
    app.set_duration_filter(0);
    app.set_folder_id("clips".into());
    app.set_folder_name("영상".into());
    let start = Instant::now();
    app.invoke_browse(Default::default(), false, false, 0);
    wait_for(app, "busy folder", || !app.get_loading()).await;
    assert!(!app.get_listing_error().is_empty());
    assert!(!app.get_catalog_error() && !app.get_private_mode());
    assert_eq!(app.get_total(), 0);
    let elapsed = start.elapsed().as_millis();
    delay(50).await;
    capture(app, &folder.join("busy-folder.jpg"));
    lock.execute_batch("ROLLBACK").unwrap();
    press(app, Key::F5);
    wait_for(app, "folder retry", || {
        !app.get_loading() && app.get_listing_error().is_empty() && app.get_total() == 2
    })
    .await;
    assert_eq!(app.get_folder_id(), "clips");
    println!("Busy folder returned in {elapsed} ms, F5 restored the same folder");

    // Select a full page in a filtered gallery, then scroll in one more result.
    let page = super::library::PAGE_SIZE as i32;
    let hash = "d".repeat(64);
    let thumb = format!("thumbnails/dd/{hash}.webp");
    fs::create_dir_all(root.join("thumbnails/dd")).unwrap();
    fs::copy(
        root.join("video-media/clip0/poster.webp"),
        root.join(&thumb),
    )
    .unwrap();
    lock.execute(
        "WITH RECURSIVE seq(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM seq WHERE i<?1)
         INSERT INTO assets SELECT 'img'||i,'Photo','photo.jpg',?2,'assets/dd/'||?2||'.jpg',
         ?3,'image',1280,720,'normal','2026-10-31','direct',1,NULL,NULL,NULL,NULL FROM seq",
        rusqlite::params![page, hash, thumb],
    )
    .unwrap();
    app.set_folder_id(Default::default());
    app.set_folder_name(Default::default());
    app.set_media_filter(1);
    app.invoke_browse(Default::default(), false, false, 0);
    wait_for(app, "first image page", || !app.get_loading()).await;
    assert!(app.get_more() && app.get_matching_count() == page + 1);
    app.invoke_select_page();
    assert_eq!(app.get_marked_count(), page);
    delay(90).await;
    capture(app, &folder.join("loaded-selection.jpg"));
    press(app, Key::End);
    wait_for(app, "last image", || app.get_total() == page + 1).await;
    assert_eq!(app.get_marked_count(), page);
    assert_eq!(app.get_marks().row_data(page as usize), Some(false));
    app.invoke_clear_selection();
}

// Measure a run of confirmations against a generated catalog, without a server.
#[cfg(feature = "home-account")]
async fn release_latency(app: &Trial, folder: &std::path::Path) {
    let root = folder.join("new-books");
    std::fs::create_dir(&root).unwrap();
    drop(app_lib::library::Library::open(&root).unwrap());
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch(
        "BEGIN;
         WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<149)
         INSERT INTO collections(id,name,type,created_at,updated_at)
            SELECT printf('m%03d',n),printf('Book %03d',n),'manga','2026','2026' FROM seq;
         INSERT INTO collection_external_bindings(collection_id,provider,external_id,provider_data_json,created_at,updated_at)
            SELECT id,'kakao',id,'{}','t','t' FROM collections;
         INSERT INTO release_watch_subscriptions(collection_id,provider)
            SELECT id,'kakao' FROM collections ORDER BY id LIMIT 11;
         WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<14)
         INSERT INTO collection_volume_sources(collection_id,volume_number,provider,provider_item_id,title,publication_date,provider_data_json,created_at,updated_at)
            SELECT id,n,'kakao',id||'-'||n,n,'2026-10-01','{}','t','t' FROM collections,seq;
         INSERT INTO release_watch_events(id,collection_id,provider,event_kind,volume_number,detected_at)
            SELECT collection_id,collection_id,'kakao','new_volume',14,'2026-10-02' FROM release_watch_subscriptions;
         COMMIT;"
    ).unwrap();
    let editor = std::sync::Arc::new(super::home_notes::Editor::for_assets(&root).unwrap());
    super::release_hub::attach(app, Some(root), move || Some(editor.clone()));
    app.set_allow_asset_edit(true);
    app.invoke_show_home("2026-10-31".into());
    wait_for(app, "home", || {
        app.get_home_open() && !app.get_home_loading()
    })
    .await;
    let hub = app.global::<super::ReleaseHub>();
    app.invoke_release_page(true);
    wait_for(app, "new books", || hub.get_unread() == 11).await;
    delay(120).await;
    let click =
        |x, y| super::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    for row in 0..3 {
        let start = Instant::now();
        click(690., 132. + 188. * row as f32);
        while hub.get_busy() {
            assert!(start.elapsed() < Duration::from_secs(6));
            delay(1).await;
        }
        println!("Book {}: {} us", row + 1, start.elapsed().as_micros());
        assert_eq!(hub.get_unread(), 10 - row);
        assert_eq!(
            hub.get_cards().row_data(2 * row as usize).unwrap().unread,
            0
        );
        delay(100).await;
    }
    click(1155., 81.);
    delay(45).await;
    let start = Instant::now();
    assert!(hub.get_can_undo() && hub.get_unread() == 0);
    click(1155., 81.);
    assert_eq!(hub.get_unread(), 8);
    let revision = hub.get_revision();
    click(1155., 81.);
    delay(8100).await;
    wait_for(app, "all notices", || {
        !hub.get_busy() && hub.get_unread() == 0
    })
    .await;
    println!(
        "All: {} us, list rebuilds: {}",
        start.elapsed().as_micros(),
        hub.get_revision() - revision
    );
    assert_eq!(
        hub.get_revision(),
        revision,
        "Confirming scheduled volumes rebuilt the list"
    );
    assert_eq!(hub.get_cards().row_count(), 11);
    assert!(hub
        .get_cards()
        .iter()
        .all(|c| c.unread == 0 && c.note.is_empty() && c.detail.is_empty()));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM release_watch_events WHERE read_at IS NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

// A fresh directory under the check output is the only writable catalog here.
#[cfg(feature = "home-account")]
fn release_fixture(folder: &std::path::Path) {
    let root = folder.join("release-check");
    std::fs::create_dir(&root).unwrap();
    drop(app_lib::library::Library::open(&root).unwrap());
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch("INSERT INTO collections(id,name,type,created_at,updated_at) VALUES('book','Book','manga','2026','2026');
        INSERT INTO collection_external_bindings(collection_id,provider,external_id,provider_data_json,created_at,updated_at) VALUES ('book','kakao','k','{}','t','t');
        INSERT INTO release_watch_subscriptions(collection_id,provider) VALUES('book','kakao');
        INSERT INTO collection_volume_sources(collection_id,volume_number,provider,provider_item_id,title,publication_date,provider_data_json,created_at,updated_at) VALUES('book',2,'kakao','v2','2','2026-10-01','{}','t','t');
        INSERT INTO release_watch_events(id,collection_id,provider,event_kind,volume_number,detected_at)
            VALUES('first','book','kakao','new_volume',1,'2026-10-01'),('second','book','kakao','new_volume',2,'2026-10-02');").unwrap();
    let today = chrono::Local::now().date_naive();
    let entries = serde_json::json!([{"id":"igdb:42","title":"Game","kind":"game","provider":"igdb","externalId":"42","platforms":[],"precision":"exact","date":today.to_string(),"popularity":1.0,"dates":[]}]);
    db.execute("INSERT INTO release_calendar_cache(provider,fetched_at,range_start,range_end,entries_json) VALUES('igdb',?1,?2,?2,?3)",rusqlite::params![chrono::Utc::now().to_rfc3339(),today.to_string(),entries.to_string()]).unwrap();
    let session = super::home_notes::Editor::for_assets(&root).unwrap();
    let ed = &session.inner;
    let books = ed.pc_release_snapshot(true).unwrap();
    assert_eq!(
        books["board"][0]["releaseSchedule"]["kakao"]["volumes"][0]["volumeNumber"],
        2
    );
    ed.pc_release_read(true, [("book".into(), vec!["first".into()])].into())
        .unwrap();
    let after = ed.pc_release_snapshot(true).unwrap();
    assert_eq!(after["inbox"].as_array().unwrap().len(), 1);
    assert_eq!(after["inbox"][0]["event"]["id"], "second");
    assert_eq!(
        ed.pc_release_snapshot(false).unwrap()["calendar"]["entries"][0]["id"],
        "igdb:42"
    );
    ed.pc_release_interest("igdb:42", true).unwrap();
    assert_eq!(
        ed.pc_release_snapshot(false).unwrap()["wishlist"][0]["id"],
        "igdb:42"
    );
    ed.pc_release_interest("igdb:42", false).unwrap();
    assert_eq!(
        ed.pc_release_snapshot(false).unwrap()["wishlist"],
        serde_json::json!([])
    );
    println!("Cached calendar, local wishlist and exact book acknowledgements passed");
}

#[cfg(feature = "home-account")]
async fn catalog_edits(app: &Trial, folder: &std::path::Path) {
    use app_lib::library::{
        models::{
            ClassificationKind, CreateAlbum, CreateClassification, ImportSource, IngestMediaRequest,
        },
        Library,
    };
    release_fixture(folder);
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
    let classification_case = std::env::var_os("LAKOMICS_CHECK_CLASSIFICATION")
        .map(|_| classification::prepare(&root, &db));
    app.set_media_filter(0);
    app.set_duration_filter(0);
    app.set_folder_id(Default::default());
    app.set_folders_ready(false);
    let manga = app.global::<super::Comics>();
    manga.set_editable(true);
    super::gallery::library(app, root.clone());
    wait_for(app, "generated edit gallery", || {
        !app.get_loading() && app.get_total() == 2
    })
    .await;
    app.set_allow_asset_edit(true);
    wait_for(app, "folders", || app.get_folders_ready()).await;
    if std::env::var_os("LAKOMICS_CHECK_WORKS").is_some() {
        work_editor_check(app, folder).await;
        return;
    }
    if let Some(case) = classification_case {
        classification::check(app, folder, &db, case).await;
        return;
    }
    let folders = || {
        app.get_folders()
            .iter()
            .filter(|f| f.name.starts_with("Folder "))
            .collect::<Vec<_>>()
    };
    let first = folders()[0].id.clone();
    let second = folders()[1].id.clone();

    // A permanently open fixture writer would mask the Windows WAL cleanup
    // lock. Navigate as the last background writer closes in an edit session.
    #[cfg(windows)]
    let (session, closing) = {
        let session = super::home_notes::Editor::for_assets(&root).unwrap();
        let closing = std::thread::spawn(move || drop(db));
        delay(50).await;
        (session, closing)
    };
    // Two clicks before the first callback runs must show the last folder.
    for y in [243., 277.] {
        super::desktop_check::click(app, 76., y, slint::platform::PointerEventButton::Left);
    }
    wait_for(app, "rapid folder change", || !app.get_loading()).await;
    assert_eq!(app.get_folder_id(), second);
    assert_eq!(app.get_total(), 1);
    assert!(app.get_listing_error().is_empty());
    #[cfg(windows)]
    let db = {
        closing.join().unwrap();
        let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
        db.execute_batch("SELECT count(*) FROM assets;").unwrap();
        drop(session);
        db
    };
    app.invoke_navigate(0);
    wait_for(app, "return to all", || {
        !app.get_loading() && app.get_total() == 2
    })
    .await;
    app.invoke_visit(5, "settings".into(), Default::default());
    delay(90).await;
    super::desktop_check::click(app, 92., 246., slint::platform::PointerEventButton::Left);
    wait_for(app, "catalog interval", || manga.get_schedule_seconds() > 0).await;
    manga.invoke_schedule(false, 21600);
    wait_for(app, "disable automatic updates", || {
        !manga.get_schedule_busy()
    })
    .await;
    assert!(
        manga.get_schedule_error().is_empty(),
        "{}",
        manga.get_schedule_error()
    );
    assert_eq!(db.query_row("SELECT update_enabled, update_interval_seconds FROM online_catalog_settings WHERE singleton=1",
        [], |r| Ok((r.get::<_,bool>(0)?,r.get::<_,i32>(1)?))).unwrap(), (false,21600));
    assert_eq!(manga.get_schedule_seconds(), 21600);
    assert!(!manga.get_schedule_enabled());
    capture(app, &folder.join("catalog-update-settings.jpg"));
    press(app, Key::Escape);
    assert!(!app.get_settings_open());
    manga.set_editable(false);
    app.global::<super::IndexTree>()
        .invoke_reorder(second.clone(), first, false);
    wait_for(app, "folder reorder", || !app.get_folder_saving()).await;
    app.set_folders_ready(false);
    app.invoke_request_folders();
    wait_for(app, "folder reload", || app.get_folders_ready()).await;
    assert_eq!(folders()[0].id, second);

    // A cached translation belongs only to the displayed original, never its neighbor.
    let translated = app.global::<super::AssetActions>().invoke_asset_id(0);
    db.execute_batch("INSERT OR IGNORE INTO auto_tag_vocabulary(tag,category) VALUES ('sky','general'),('cloud','general')").unwrap();
    db.execute(
        "INSERT INTO asset_auto_tags(asset_id,tag,score) VALUES (?1,'sky',0.93)",
        [translated.as_str()],
    )
    .unwrap();
    db.execute(
        "INSERT INTO asset_image_text(asset_id,payload,digest,updated_at) VALUES(?1,?2,'fixture','2026-10-31')",
        rusqlite::params![translated.as_str(),r#"[{"original":"hello","korean":"안녕","box":{"x0":60,"y0":120,"x1":300,"y1":220}}]"#],
    ).unwrap();
    // Hold the refresh response while checking the immediately visible local text.
    // This binding belongs only to the generated catalog, without a network session.
    let (reply, incoming) = std::sync::mpsc::channel::<&'static str>();
    let incoming = std::sync::Arc::new(std::sync::Mutex::new(incoming));
    let reads = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let pending = reads.clone();
    let path = root.join("library.sqlite");
    crate::viewer_actions::text::bind(app, root.clone(), move |_| {
        let (path, incoming, pending) = (path.clone(), incoming.clone(), pending.clone());
        Some(Box::new(move |asset| {
            pending.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let korean = incoming
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .map_err(|_| "응답 시간 초과")?;
            let db = rusqlite::Connection::open(path).unwrap();
            let payload = serde_json::json!([{"original":"hello", "korean":korean}]).to_string();
            db.execute("INSERT OR REPLACE INTO asset_image_text(asset_id,payload,digest,updated_at) VALUES(?1,?2,'remote','2026-12-01')",
                [asset, &payload]).unwrap();
            Ok(app_lib::library::MemoEditor::viewer_text(&db, asset))
        }))
    });
    app.invoke_open_at(0);
    let viewer = app.global::<super::ViewerActions>();
    wait_for(app, "translation", || viewer.get_lines().row_count() == 1).await;
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "t".into() });
    app.window()
        .dispatch_event(WindowEvent::KeyReleased { text: "t".into() });
    assert!(viewer.get_expanded() && app.get_info_open());
    assert_eq!(viewer.get_lines().row_data(0).unwrap().korean, "안녕");
    delay(230).await;
    app.window().dispatch_event(WindowEvent::PointerMoved {
        position: slint::LogicalPosition::new(520., 24.),
    });
    delay(150).await;
    capture(app, &folder.join("viewer-translation.jpg"));
    viewer.invoke_select(0);
    reply.send("새 번역").unwrap();
    let fresh = || {
        viewer
            .get_lines()
            .row_data(0)
            .is_some_and(|line| line.korean == "새 번역")
    };
    wait_for(app, "updated translation", fresh).await;
    assert!(viewer.get_expanded() && viewer.get_selected() == -1);
    capture(app, &folder.join("viewer-updated.jpg"));
    let actions = app.global::<super::AssetActions>();
    actions.invoke_begin(
        "like".into(),
        slint::ModelRc::new(slint::VecModel::from(vec![0])),
    );
    wait_for(app, "viewer favorite", || {
        !actions.get_busy() && app.get_likes().row_data(0) == Some(true)
    })
    .await;
    assert_eq!(app.get_current(), 0);
    press(app, Key::RightArrow);
    wait_for(app, "clear translation", || {
        app.get_loaded() == 1 && viewer.get_lines().row_count() == 0
    })
    .await;
    let requests = || reads.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(requests(), 1);
    wait_for(app, "dwelled translation request", || requests() == 2).await;
    press(app, Key::LeftArrow);
    wait_for(app, "first image cache", || {
        app.get_loaded() == 0 && fresh()
    })
    .await;
    reply.send("다른 사진").unwrap();
    delay(400).await;
    assert!(fresh());
    assert_eq!(requests(), 2);
    app.invoke_close_viewer();
    println!("Cached translation, refresh, dwell and late adjacent response passed");

    app.set_info_open(true);
    app.invoke_choose(0, false, false);
    wait_for(app, "creator", || app.get_facts_owner() == 0).await;
    delay(270).await;
    let editor = app.global::<super::Metadata>();
    capture(app, &folder.join("creator-panel.jpg"));
    super::desktop_check::click(app, 1250., 527., slint::platform::PointerEventButton::Left);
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
    // The same image can have a prediction and a manual addition. Undo must
    // restore their respective sources, including after a fresh tag import.
    assert!(app.get_tags().iter().any(|row| row.key == "sky"));
    let tags = |op: &str, key: &str| editor.invoke_tag_action(op.into(), key.into());
    tags("open", "");
    wait_for(app, "tag vocabulary", || !editor.get_tag_busy()).await;
    assert!(editor.get_tag_open(), "{}", editor.get_tag_message());
    delay(80).await;
    commit(app, "구름");
    wait_for(app, "unused Korean tag", || {
        editor.get_tag_results().iter().any(|t| t.key == "cloud")
    })
    .await;
    capture(app, &folder.join("tag-add.jpg"));
    press(app, Key::Return);
    wait_for(app, "manual tag", || {
        !editor.get_tag_busy() && app.get_tags().iter().any(|t| t.key == "cloud")
    })
    .await;
    for tag in ["cloud", "sky"] {
        tags("remove", tag);
        wait_for(app, "removed tag", || {
            editor.get_tag_undo() && !app.get_tags().iter().any(|t| t.key == tag)
        })
        .await;
        if tag == "sky" {
            capture(app, &folder.join("tag-undo.jpg"));
            editor.set_tag_query("SKY".into());
            tags("search", "");
            assert_eq!(editor.get_tag_results().row_data(0).unwrap().key, "sky");
        }
        tags("undo", "");
        wait_for(app, "restore tag", || {
            !editor.get_tag_busy() && app.get_tags().iter().any(|t| t.key == tag)
        })
        .await;
    }
    assert_eq!(
        db.query_row(
            "SELECT group_concat(tag||':'||state) FROM asset_auto_tag_edits WHERE asset_id=?1",
            [translated.as_str()],
            |row| row.get::<_, String>(0)
        )
        .unwrap(),
        "cloud:added"
    );
    tags("close", "");
    println!("Korean and English tags, first use and both undo sources passed");

    // The catalog can cache a suggestion before this asset has an artist.
    // Use a real known creator as the reference, then verify the explicit assignment.
    let cache = root.join(".cache/artist-style");
    std::fs::create_dir_all(&cache).unwrap();
    let ranking = rusqlite::Connection::open(cache.join("features.sqlite")).unwrap();
    let actions = app.global::<super::AssetActions>();
    let unknown = actions.invoke_asset_id(1);
    #[cfg(windows)]
    {
        let editor = super::home_notes::Editor::for_assets(&root).unwrap();
        let (files, preview, guard) = editor
            .inner
            .stage_drag(
                &[actions.invoke_asset_id(0).into(), unknown.to_string()],
                false,
            )
            .unwrap();
        assert!(files.len() == 2 && files.iter().all(|p| p.is_file()) && preview.is_file());
        drop(guard);
        assert!(!files.iter().any(|p| p.exists()));
    }
    ranking
        .execute_batch(
            "CREATE TABLE suggestions(asset_id,artist_id,score,runner_up_artist);
        CREATE TABLE suggestion_references(asset_id,reference_asset_id,score);",
        )
        .unwrap();
    ranking
        .execute(
            "INSERT INTO suggestions VALUES(?1,'artist',0.92,NULL)",
            [unknown.as_str()],
        )
        .unwrap();
    ranking
        .execute(
            "INSERT INTO suggestion_references VALUES(?1,?2,0.92)",
            [unknown.as_str(), actions.invoke_asset_id(0).as_str()],
        )
        .unwrap();
    drop(ranking);
    app.invoke_visit(3, "style:unknown:none".into(), "작가 미상".into());
    let artist = app.global::<super::ArtistHub>();
    wait_for(app, "suggestions", || {
        !app.get_loading() && artist.get_details() && artist.get_style_count() == 1
    })
    .await;
    assert_eq!(app.get_total(), 1);
    artist.invoke_open_styles();
    wait_for(app, "suggestion preview", || {
        artist
            .get_style_images()
            .iter()
            .any(|r| r.cover.size().width > 0)
    })
    .await;
    capture(app, &folder.join("style-browser.jpg"));
    artist.invoke_close();
    app.invoke_navigate(0);
    wait_for(app, "suggestion return", || {
        !app.get_loading() && app.get_total() == 2
    })
    .await;
    app.set_info_open(true);
    app.invoke_choose(1, false, false);
    wait_for(app, "similar artist", || {
        app.get_facts_owner() == 1 && app.get_facts().references.row_count() == 1
    })
    .await;
    capture(app, &folder.join("style-reference.jpg"));
    let dock = app.global::<super::InspectorData>();
    dock.invoke_open_reference(0);
    wait_for(app, "reference original", || {
        app.get_post_mode() && app.get_loaded() == 0
    })
    .await;
    app.invoke_close_viewer();
    wait_for(app, "reference return", || {
        app.get_facts_owner() == 1 && app.get_facts().references.row_count() == 1
    })
    .await;
    dock.invoke_resolve(true);
    wait_for(app, "confirm suggested artist", || {
        !dock.get_busy() && app.get_facts_owner() == 1 && !app.get_facts().artist_id.is_empty()
    })
    .await;
    assert!(app.get_facts().candidate_id.is_empty());
    app.set_info_open(false);
    delay(230).await;
    app.invoke_select_page();
    let actions = app.global::<super::AssetActions>();
    super::desktop_check::drag_folder(app, (280., 155.), (40., 164.), false).await;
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
    let before_likes = app.get_likes().iter().collect::<Vec<_>>();
    assert_eq!(before_likes.iter().filter(|v| **v).count(), 1);
    actions.invoke_begin(
        "like".into(),
        slint::ModelRc::new(slint::VecModel::from(vec![0, 1])),
    );
    wait_for(app, "mixed favorites without confirmation", || {
        !actions.get_busy() && !app.get_loading() && actions.get_op().is_empty()
            && app.get_likes().iter().all(|v| v)
    }).await;
    assert_eq!(actions.get_undo_ids().row_count(), 1);
    actions.invoke_undo();
    wait_for(app, "restore original mixed favorites", || {
        !actions.get_busy() && !app.get_loading() && app.get_likes().iter().eq(before_likes.iter().copied())
    }).await;
    app.invoke_select_page();
    press(app, Key::Delete);
    wait_for(app, "moving both items to trash", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    assert_eq!(app.get_total(), 0, "{}", actions.get_problem());
    assert_eq!(actions.get_undo_ids().row_count(), 2);
    capture(app, &folder.join("undo-trash.jpg"));
    actions.invoke_undo();
    wait_for(app, "undo trash", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    assert_eq!(app.get_total(), 2, "{}", actions.get_problem());
    // Deleting from the viewer moves on, and undo brings the same image back.
    app.invoke_open_at(0);
    press(app, Key::Delete);
    wait_for(app, "viewer trash", || {
        !actions.get_busy() && app.get_current() == 1
    })
    .await;
    assert_eq!(actions.get_undo_ids().row_count(), 1);
    delay(300).await;
    capture(app, &folder.join("viewer-trash.jpg"));
    actions.invoke_undo();
    wait_for(app, "viewer trash undo", || {
        !actions.get_busy() && app.get_current() == 0
    })
    .await;
    app.invoke_close_viewer();
    wait_for(app, "gallery after viewer trash", || {
        !app.get_loading() && app.get_current() < 0 && app.get_total() == 2
    })
    .await;
    let before = actions.invoke_asset_id(0);
    let incoming = actions.invoke_asset_id(1);
    db.execute("INSERT INTO similarity_reviews(id,existing_asset_id,candidate_asset_id,distance,fingerprint_kind,review_kind,status,created_at) VALUES('r',?1,?2,12,'pdq-v1','historical','open','2026-12-16T00:00:00Z')",[before.as_str(),incoming.as_str()]).unwrap();
    app.invoke_show_cleanup(1);
    let sim = app.global::<super::Similarity>();
    wait_for(app, "review pair", || !sim.get_busy()).await;
    assert_eq!(sim.get_total(), 1, "{}", sim.get_problem());
    capture(app, &folder.join("review-pair.jpg"));
    app.invoke_toggle_privacy();
    assert!(sim.get_review_id().is_empty());
    app.invoke_toggle_privacy();
    wait_for(app, "review after privacy", || !sim.get_busy()).await;
    sim.invoke_decide("keep_both".into());
    wait_for(app, "keep both", || !sim.get_saving() && !sim.get_busy()).await;
    assert_eq!(sim.get_total(), 0, "{}", sim.get_problem());
    app.invoke_show_cleanup(2);
    let other = app.global::<super::Recovery>();
    wait_for(app, "video review", || !other.get_loading()).await;
    assert!(other.get_error().is_empty(), "{}", other.get_error());
    capture(app, &folder.join("video-review.jpg"));
    app.invoke_navigate_back();
    wait_for(app, "gallery after review", || !app.get_loading()).await;
    app.invoke_select_page();
    press(app, Key::Delete);
    wait_for(app, "trash for recovery", || {
        !actions.get_busy() && !app.get_loading()
    })
    .await;
    app.invoke_show_cleanup(3);
    let trash = app.global::<super::TrashHub>();
    wait_for(app, "trash list", || !trash.get_loading()).await;
    assert_eq!(trash.get_total(), 2, "{}", trash.get_problem());
    wait_for(app, "trash cover", || {
        trash.get_items().iter().any(|i| i.cover.size().width > 0)
    })
    .await;
    trash.invoke_toggle(-1);
    capture(app, &folder.join("trash-assets.jpg"));
    trash.set_confirm(true);
    app.invoke_navigate_back();
    assert!(!trash.get_confirm() && app.get_cleanup_page() == 3);
    trash.invoke_restore(-1);
    wait_for(app, "restore selection", || {
        !trash.get_busy() && !trash.get_loading()
    })
    .await;
    assert_eq!(trash.get_total(), 0, "{}", trash.get_problem());
    app.invoke_navigate_back();
    wait_for(app, "gallery after restore", || !app.get_loading()).await;
    assert_eq!(app.get_total(), 2);
    wait_for(app, "folder targets", || app.get_folders_ready()).await;
    let manager = app.global::<super::Management>();
    super::desktop_check::click(app, 76., 243., slint::platform::PointerEventButton::Right);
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
    super::desktop_check::drag_folder(app, (280., 155.), (76., 243. + row as f32 * 34.), false)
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
    let failed = root.join("damaged.png");
    std::fs::write(&failed, b"incomplete").unwrap();
    for path in [&incoming, &failed] {
        super::drop_preview::event(
            app,
            &slint::winit_030::winit::event::WindowEvent::DroppedFile(path.clone()),
        );
    }
    wait_for(app, "mixed drop", || !transfer.get_collecting()).await;
    assert_eq!(transfer.get_count(), 2);
    transfer.invoke_confirm();
    wait_for(app, "mixed report", || {
        !transfer.get_saving() && !app.get_loading()
    })
    .await;
    assert_eq!(
        transfer.get_failures().row_count(),
        1,
        "{}",
        transfer.get_result()
    );
    assert_eq!(
        transfer.get_result_files().row_data(0).unwrap(),
        "damaged.png"
    );
    assert_eq!(
        transfer.get_result_files().row_data(1).unwrap(),
        "incoming.png"
    );
    capture(app, &folder.join("import-results.jpg"));
    let existing = db
        .query_row(
            "SELECT id FROM assets WHERE original_name='incoming.png'",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap();
    transfer.invoke_result_action(0);
    wait_for(app, "duplicate viewer", || {
        app.get_post_mode() && app.get_loaded() == 0
    })
    .await;
    assert_eq!(actions.invoke_asset_id(0).as_str(), existing);
    capture(app, &folder.join("import-duplicate.jpg"));
    app.invoke_close_viewer();
    assert!(transfer.get_open() && !app.get_post_mode());
    std::fs::copy(&incoming, &failed).unwrap();
    transfer.invoke_retry(0);
    wait_for(app, "retry one source", || {
        !transfer.get_saving() && !app.get_loading()
    })
    .await;
    assert_eq!(transfer.get_count(), 1);
    assert_eq!(transfer.get_failures().row_count(), 0);
    assert_eq!(transfer.get_result_files().row_count(), 2);
    assert!(incoming.is_file() && failed.is_file());
    transfer.invoke_cancel();
    assert_eq!(app.get_total(), 3);
    println!("Multiple files, per-file failure, existing asset viewer, Back and retry passed");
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
    // Backdate the generated fixture only, so rediscovery has a real anniversary.
    db.execute_batch(
        "CREATE TEMP TABLE original_dates AS SELECT id,collected_at FROM assets;
        UPDATE assets SET collected_at=strftime('%Y-%m-%dT03:00:00Z','now','localtime','-4 years');
        UPDATE assets SET creator_name='가을',creator_handle='artist2',
            collected_at=strftime('%Y-%m-%dT03:00:00Z','now','localtime','-1 year')
            WHERE id IN (SELECT asset_id FROM asset_artist_scope WHERE scope_ref='unknown:none');",
    )
    .unwrap();
    app.invoke_navigate(1);
    wait_for(app, "artist hub", || !app.get_places_loading()).await;
    let hub = app.global::<super::ArtistHub>();
    assert!(hub.get_editable());
    let row = hub.get_artists().iter().find(|v| v.count == 2).unwrap();
    hub.invoke_edit(row.clone());
    wait_for(app, "artist profile", || {
        hub.get_links()
            .iter()
            .any(|link| link.detail.contains("@artist"))
    })
    .await;
    capture(app, &folder.join("artist-profile.jpg"));
    hub.invoke_submit("pin".into(), row.id, "".into());
    wait_for(app, "pin artist", || {
        !hub.get_saving() && !app.get_places_loading()
    })
    .await;
    assert!(
        hub.get_artists().iter().any(|r| r.pinned),
        "{}",
        hub.get_problem()
    );
    capture(app, &folder.join("artist-pinned.jpg"));
    hub.invoke_change(5);
    assert_eq!(app.get_places().row_data(0).unwrap().name, "가을");
    hub.invoke_sort_by(2);
    assert_eq!(app.get_places().row_data(0).unwrap().count, 2);
    wait_for(app, "sorted artist covers", || {
        app.get_places()
            .iter()
            .all(|a| a.covers.iter().any(|image| image.size().width > 0))
    })
    .await;
    capture(app, &folder.join("artist-sort.jpg"));
    hub.invoke_ask("pairs".into());
    hub.invoke_pair_filter(1);
    assert_eq!(hub.get_pair_indices().row_count(), 0);
    hub.invoke_pair_filter(3);
    assert_eq!(hub.get_pair_indices().row_count(), 1);
    capture(app, &folder.join("artist-filters.jpg"));
    hub.invoke_close();
    hub.invoke_ask("exclusions".into());
    wait_for(app, "artist folders", || !hub.get_exclusion_busy()).await;
    assert!(
        hub.get_exclusions().iter().any(|f| f.id == second),
        "{}",
        hub.get_problem()
    );
    for expected in [true, false] {
        hub.invoke_exclusion_toggle(second.clone());
        wait_for(app, "artist exclusion", || {
            !hub.get_exclusion_busy() && !hub.get_saving()
        })
        .await;
        assert!(
            hub.get_exclusions()
                .iter()
                .any(|f| f.id == second && f.hidden == expected),
            "{}",
            hub.get_problem()
        );
        if expected {
            capture(app, &folder.join("artist-exclusions.jpg"));
        }
    }
    hub.invoke_close();
    delay(60).await;
    wait_for(app, "exclusion refresh", || !app.get_places_loading()).await;
    let author = hub.get_artists().iter().find(|v| v.count == 2).unwrap();
    // Searching the original credit after a rename must still open this pinned artist.
    hub.invoke_submit("rename".into(), author.id.clone(), "여름".into());
    wait_for(app, "rename artist", || {
        !hub.get_saving()
            && !app.get_places_loading()
            && hub.get_artists().iter().any(|a| a.name == "여름")
    })
    .await;
    app.invoke_open_find();
    commit(app, "@artist 새작가");
    wait_for(app, "artist alias", || !app.get_find_loading()).await;
    let found = app.get_find_rows().row_data(0).unwrap();
    assert_eq!(found.kind, 3);
    assert_eq!(found.name, "여름");
    assert!(found.detail.contains("새 작가"));
    capture(app, &folder.join("find-artist.jpg"));
    press(app, Key::Return);
    assert_eq!(app.get_group_id(), author.id);
    wait_for(app, "artist rediscovery", || {
        !app.get_loading() && hub.get_anniversary().row_count() > 0
    })
    .await;
    capture(app, &folder.join("rediscovery.jpg"));
    hub.invoke_revisit(true, 0);
    wait_for(app, "anniversary viewer", || {
        app.get_post_mode() && app.get_loaded() == 0
    })
    .await;
    app.invoke_close_viewer();
    assert!(!app.get_post_mode());
    if std::env::var_os("LAKOMICS_CHECK_ARTISTS").is_some() {
        artist_connections(app, folder, &db, author).await;
        return;
    }
    db.execute_batch("UPDATE assets SET collected_at=(SELECT collected_at FROM original_dates WHERE id=assets.id)").unwrap();
    app.invoke_navigate(0);
    wait_for(app, "return to folders", || {
        !app.get_loading() && app.get_folders_ready()
    })
    .await;
    work_editor_check(app, folder).await;
    series_edits(app, folder, second).await;
    if std::env::var_os("LAKOMICS_CHECK_REVIEWS").is_some() {
        return;
    }
    app.invoke_navigate(0);
    wait_for(app, "return to gallery", || !app.get_loading()).await;
    #[cfg(windows)]
    {
        // Verify that selecting a playback time changes the actual poster on disk.
        let video_root = folder.join("poster-edit");
        std::fs::create_dir(&video_root).unwrap();
        let fixture = Library::open(&video_root).unwrap();
        let source_folder = fixture
            .create_classification(CreateClassification {
                kind: ClassificationKind::Root,
                name: "픽 확인".into(),
                parent_id: None,
            })
            .unwrap();
        // A second MP4 with the same frames but different container padding.
        let clip = std::env::current_exe()
            .unwrap()
            .with_file_name("gallery-clip.mp4");
        let mut sources = vec![clip];
        if compare_videos() {
            let padded = folder.join("second-clip.mp4");
            let mut bytes = std::fs::read(&sources[0]).unwrap();
            bytes.extend_from_slice(b"\0\0\0\x08free");
            std::fs::write(&padded, bytes).unwrap();
            sources.push(padded);
        }
        let video_count = sources.len() as i32;
        for source_path in sources {
            fixture
                .ingest_media(IngestMediaRequest {
                    source_path,
                    classification_id: None,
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
        let probe = rusqlite::Connection::open(video_root.join("library.sqlite")).unwrap();
        probe
            .execute_batch("PRAGMA journal_mode=WAL; SELECT count(*) FROM assets;")
            .unwrap();
        assert_eq!(probe.execute("UPDATE video_assets SET preparation_state='failed',preparation_error='video_preparation_failed' WHERE asset_id=(SELECT asset_id FROM video_assets WHERE preparation_state='pending' LIMIT 1)",[]).unwrap(),1);
        drop(fixture);
        let counts = crate::library::sidebar_counts(&video_root, false).unwrap();
        assert_eq!((counts[0], counts[3]), (video_count, video_count));
        app.set_auto_assets(true);
        super::gallery::library(app, video_root.clone());
        wait_for(app, "video edit gallery", || {
            !app.get_loading() && app.get_total() == video_count
        })
        .await;
        if video_count == 2 {
            let pending = app.get_video_states().iter().position(|v| v == 1).unwrap();
            app.invoke_choose(pending as i32, true, false);
            let start = Instant::now();
            while app.get_loading() || app.get_video_states().iter().any(|v| matches!(v, 1 | 2)) {
                assert!(
                    start.elapsed() < Duration::from_secs(45),
                    "idle video preparation"
                );
                delay(50).await;
            }
            assert_eq!(app.get_video_states().row_data(pending), Some(0));
            wait_for(app, "background thumbnail", || {
                app.get_previews()
                    .row_data(pending)
                    .is_some_and(|i| i.size().width > 1)
            })
            .await;
            assert_eq!(app.get_marks().row_data(pending), Some(true));
            app.invoke_clear_selection();
            println!("Background video preparation preserved the failed item");
        }
        let failed = app
            .get_video_states()
            .iter()
            .position(|v| v == 3)
            .expect("failed poster is visible");
        capture(app, &folder.join("poster-failed.jpg"));
        app.set_info_open(true);
        app.invoke_choose(failed as i32, false, false);
        wait_for(app, "failed video details", || {
            app.get_facts_owner() == failed as i32
        })
        .await;
        assert!(!app.get_facts_failed() && !app.get_related_failed());
        app.set_info_open(false);
        let transfer = app.global::<super::Transfer>();
        transfer.invoke_prepare_video(failed as i32);
        let started = Instant::now();
        while !transfer.get_preparing().is_empty() || app.get_loading() {
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "retry video preparation timed out"
            );
            delay(40).await;
        }
        assert!(
            app.get_video_states().iter().all(|v| v == 0),
            "{}",
            actions.get_message()
        );
        work_editor::video_in_work(app, &probe).await;
        app.invoke_open_at(0);
        wait_for(app, "playback clock", || {
            app.get_frame_number() > 0 && viewer.invoke_playback_ms(viewer.get_software_ms()) > 0
        })
        .await;
        let controls = app.global::<super::VideoControls>();
        wait_for(app, "catalog video duration", || {
            controls.get_duration_ms() > 6000
        })
        .await;
        app.set_paused(true);
        delay(120).await;
        let before = controls.get_position_ms();
        press(app, Key::RightArrow);
        wait_for(app, "5 second seek", || {
            (controls.get_position_ms() - before - 5000).abs() < 275
        })
        .await;
        assert_eq!(app.get_current(), 0);
        let hover = |y| {
            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(410., y),
            })
        };
        hover(app.get_view_height() - if app.get_strip_visible() { 216. } else { 76. });
        wait_for(app, "timeline preview", || {
            controls.get_preview().size().width > 0
        })
        .await;
        capture(app, &folder.join("video-timeline.jpg"));
        hover(180.);
        wait_for(app, "dismiss timeline preview", || {
            controls.get_preview().size().width == 0
        })
        .await;
        viewer.invoke_save_poster(viewer.invoke_playback_ms(viewer.get_software_ms()));
        wait_for(app, "save poster", || !viewer.get_saving()).await;
        let path: String = probe
            .query_row(
                "SELECT thumbnail_relative_path FROM assets WHERE id=?1",
                [actions.invoke_asset_id(0).as_str()],
                |r| r.get(0),
            )
            .unwrap();
        assert!(
            path.contains("/custom-") && video_root.join(&path).is_file(),
            "{}",
            viewer.get_message()
        );
        app.invoke_close_viewer();
        if compare_videos() {
            wait_for(app, "poster reload", || !app.get_loading()).await;
            app.invoke_select_page();
            app.invoke_show_cleanup(2);
            wait_for(app, "comparison library", || !other.get_loading()).await;
            other.invoke_run("start".into(), -1);
            wait_for(app, "analysis request", || !other.get_busy()).await;
            assert!(other.get_error().is_empty(), "{}", other.get_error());
            let start = Instant::now();
            while other.get_running() && start.elapsed() < Duration::from_secs(105) {
                delay(80).await;
            }
            assert!(
                !other.get_running() && other.get_error().is_empty(),
                "{}",
                other.get_error()
            );
            let result:(String,i32) = probe.query_row("SELECT state, (SELECT count(*) FROM video_similarity_scan_items WHERE state='failed') FROM video_similarity_scans", [], |r| Ok((r.get(0)?,r.get(1)?))).unwrap();
            assert_eq!(result, ("completed".to_owned(), 0));
            capture(app, &folder.join("video-scan.jpg"));
            println!("Video comparison: {}", other.get_status());
            assert_eq!(other.get_rows().row_count(), 2, "{}", other.get_status());
            let raw: String = probe
                .query_row(
                    "SELECT evidence_json FROM video_similarity_reviews WHERE state='open'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let evidence: serde_json::Value = serde_json::from_str(&raw).unwrap();
            let pairs = evidence["matches"].as_array().unwrap();
            assert!(!pairs.is_empty());
            assert_eq!(other.get_frame_matches().row_count(), pairs.len());
            for (line, pair) in other.get_frame_matches().iter().zip(pairs) {
                let mut fields = line.split_whitespace();
                for side in ["leftRequestedAtMs", "rightRequestedAtMs"] {
                    let (min, rest) = fields.next().unwrap().split_once(':').unwrap();
                    let ms = min.parse::<u64>().unwrap() * 60_000
                        + rest.replace('.', "").parse::<u64>().unwrap();
                    assert_eq!(ms, pair[side].as_u64().unwrap());
                    fields.next();
                }
                assert_eq!(
                    fields.next().unwrap().parse::<u64>().unwrap(),
                    pair["distance"].as_u64().unwrap()
                );
            }
            other.set_show_matches(true);
            delay(80).await;
            capture(app, &folder.join("video-frames.jpg"));
            other.invoke_toggle_side(0);
            other.invoke_toggle_side(1);
            wait_for(app, "side by side", || {
                other.get_left_frame().size().width > 0 && other.get_right_frame().size().width > 0
            })
            .await;
            capture(app, &folder.join("video-playing.jpg"));
            other.invoke_run("keep_both".into(), -1);
            wait_for(app, "keep both videos", || !other.get_busy()).await;
            assert_eq!(other.get_rows().row_count(), 0, "{}", other.get_error());
            assert!(!other.get_show_matches() && other.get_frame_matches().row_count() == 0);
            assert_eq!(
                other.get_left_frame().size().width + other.get_right_frame().size().width,
                0
            );
            app.invoke_navigate_back();
        }
        if video_count == 1 {
            let id: String = probe
                .query_row("SELECT asset_id FROM video_assets LIMIT 1", [], |r| {
                    r.get(0)
                })
                .unwrap();
            app.set_auto_assets(false);
            let editor = crate::home_notes::Editor::for_assets(&video_root).unwrap();
            editor
                .inner
                .manage_assets("folder-add", &[id.clone()], &source_folder.id)
                .unwrap();
            drop(editor);
            pick_viewer(app, folder, &source_folder.id, &id, &probe).await;
        }
        println!("Artist assignment, pin and video poster persistence passed");
    }
    app.set_allow_asset_edit(false);
    println!("Temporary album assignment, Korean destination search and trash cancellation and undo passed");
}

#[cfg(feature = "home-account")]
async fn series_edits(app: &Trial, folder: &std::path::Path, id: slint::SharedString) {
    async fn save(app: &Trial, op: &str, id: &str, value: &str) {
        let hub = app.global::<super::SeriesHub>();
        hub.invoke_submit(op.into(), id.into(), value.into());
        wait_for(app, op, || {
            !hub.get_saving()
                && !app.get_loading()
                && !app.get_series_loading()
                && app.get_folders_ready()
        })
        .await;
        assert!(
            hub.get_dialog().is_empty() && hub.get_editable(),
            "{op}: {} {}",
            hub.get_problem(),
            app.global::<super::AssetActions>().get_message()
        );
    }
    let hub = app.global::<super::SeriesHub>();
    let manager = app.global::<super::Management>();
    let folder_row = app.get_folders().iter().find(|f| f.id == id).unwrap();
    manager.invoke_open(
        false,
        id.clone(),
        folder_row.name.clone(),
        "".into(),
        "".into(),
        false,
        false,
        40.,
        200.,
    );
    manager.invoke_action("register".into());
    assert_eq!(hub.get_dialog(), "register");
    capture(app, &folder.join("series-register.jpg"));
    save(app, "register", "", "").await;
    assert_eq!(app.get_series_id(), id);
    assert_eq!(app.get_total(), hub.get_total());
    assert!(app.get_total() >= 2);
    let select =
        || app.invoke_series_selection(slint::ModelRc::new(slint::VecModel::from(vec![0i32])));
    select();
    assert_eq!(hub.get_selection_count(), 1);
    capture(app, &folder.join("series-selection.jpg"));
    let promo = app.global::<super::Promotion>();
    hub.invoke_compose(true);
    wait_for(app, "creation selection", || !promo.get_busy()).await;
    assert!(promo.get_ready(), "{}", promo.get_problem());
    assert_eq!(promo.get_count(), 1);
    promo.set_name("하늘".into());
    promo.invoke_run("clear".into(), -1);
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "save manual character", || !promo.get_busy()).await;
    assert!(promo.get_done(), "{}", promo.get_problem());
    promo.invoke_close();
    wait_for(app, "reload manual character", || {
        !app.get_loading() && !app.get_series_loading() && app.get_folders_ready()
    })
    .await;
    wait_for(app, "character thumbnail", || {
        hub.get_cards()
            .iter()
            .any(|r| r.name == "하늘" && r.cover.size().width > 0)
    })
    .await;
    delay(80).await;
    assert_eq!(hub.get_shelf_rows(), 1);
    capture(app, &folder.join("series-film-1row.jpg"));
    hub.set_shelf_rows(0);
    delay(80).await;
    capture(app, &folder.join("series-film-folded.jpg"));
    hub.set_shelf_rows(1);
    delay(80).await;
    let first = hub.get_members().row_data(0).unwrap();
    assert_eq!(first.count, 1);
    assert!(first.manual);
    let review_db = rusqlite::Connection::open(folder.join("asset-edits/library.sqlite")).unwrap();
    let asset = app.global::<super::AssetActions>().invoke_asset_id(1);
    review_db.execute("INSERT INTO character_tagger_candidates SELECT ?1,id,content_hash,'recommendation',0.94,0.2,'now' FROM assets WHERE id=?2",[first.id.as_str(),asset.as_str()]).unwrap();
    let o = app.global::<super::Organizer>();
    let home_start = Instant::now();
    app.invoke_show_home(Default::default());
    let task = || {
        app.get_attention()
            .iter()
            .position(|row| row.label == "확인")
    };
    wait_for(app, "Home confirmation entry", || task().is_some()).await;
    println!("Home to confirmation entry {:?}", home_start.elapsed());
    let started = Instant::now();
    app.invoke_open_home_task(task().unwrap() as i32);
    wait_for(app, "Home confirmation overview", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "overview");
    assert_eq!(o.get_total(), 1, "{}", o.get_problem());
    assert_eq!(o.get_tiles().row_count(), 1);
    let opening = started.elapsed();
    wait_for(app, "character review thumbnail", || {
        o.get_covers().iter().any(|image| image.size().width > 0)
    })
    .await;
    capture(app, &folder.join("review-overview.jpg"));
    o.invoke_review_list("similar".into());
    wait_for(app, "Home series picker", || {
        o.get_review_folders().row_count() > 0
    })
    .await;
    capture(app, &folder.join("review-series.jpg"));
    o.set_review_kind(Default::default());
    let started = Instant::now();
    super::desktop_check::click(app, 300., 170., slint::platform::PointerEventButton::Left);
    wait_for(app, "Home first review image", || {
        !o.get_busy() && o.get_main().size().width > 0
    })
    .await;
    assert_eq!(o.get_mode(), "confirm");
    println!(
        "Home overview {opening:?}, character to first photo {:?}",
        started.elapsed()
    );
    capture(app, &folder.join("home-first-photo.jpg"));
    if std::env::var_os("LAKOMICS_CHECK_REVIEWS").is_some() {
        let last = Instant::now();
        press(app, Key::LeftArrow);
        wait_for(app, "Home last judgment", || !o.get_busy()).await;
        assert_eq!(o.get_count(), 0, "{}", o.get_problem());
        assert_eq!(o.get_history_count(), 1);
        println!("Last judgment to Home summary {:?}", last.elapsed());
        delay(60).await;
        let close = Instant::now();
        press(app, Key::Return);
        wait_for(app, "Home overview after judgment", || {
            o.get_mode() == "overview" && !o.get_busy()
        })
        .await;
        assert_eq!(o.get_total(), 0, "{}", o.get_problem());
        assert_eq!(o.get_tiles().row_count(), 0);
        println!("Home summary to overview {:?}", close.elapsed());
        let exit = Instant::now();
        app.invoke_navigate_back();
        wait_for(app, "Home after review", || {
            app.get_home_open() && o.get_mode().is_empty() && task().is_none()
        })
        .await;
        println!("Home overview to updated Home {:?}", exit.elapsed());
        // Inspect native controls on the generated library, without starting
        // a scheduled task or changing the user's machine configuration.
        wait_for(app, "assets after final judgment", || {
            !app.get_loading() && !app.get_home_loading() && !app.get_catalog_error()
        })
        .await;
        app.set_auto_assets(true);
        app.invoke_visit(5, "settings".into(), Default::default());
        assert!(app.get_settings_open());
        let click = |x, y| {
            super::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left)
        };
        delay(80).await;
        click(92., 110.);
        let a = app.global::<super::Automation>();
        delay(120).await;
        wait_for(app, "automatic settings", || !a.get_busy()).await;
        capture(app, &folder.join("automation-overview.jpg"));
        assert!(a.get_available(), "{} {}", a.get_status(), a.get_note());
        let rail = app.get_sidebar_width().clamp(188., 256.);
        let width = app
            .window()
            .size()
            .to_logical(app.window().scale_factor())
            .width;
        let x = rail + ((width - rail - 800.) / 2.).max(28.);
        click(x + 150., 86.);
        delay(80).await;
        wait_for(app, "recognition settings", || !a.get_busy()).await;
        capture(app, &folder.join("automation.jpg"));
        history_check(app, folder, &review_db, first.id.as_str(), x).await;
        click(x + 150., 86.);
        delay(80).await;
        wait_for(app, "recognition settings after history", || !a.get_busy()).await;
        click(x + 80., 410.);
        delay(80).await;
        wait_for(app, "recognition series", || !a.get_busy()).await;
        capture(app, &folder.join("recognition-series.jpg"));
        let index = a
            .get_rows()
            .iter()
            .position(|r| r.id == id)
            .expect("registered series");
        click(x + 64., 182. + index as f32 * 38.);
        delay(80).await;
        wait_for(app, "recognition counts", || !a.get_busy()).await;
        capture(app, &folder.join("readiness.jpg"));
        assert!(
            a.get_rows().iter().any(|r| r.name == "하늘"),
            "{}",
            a.get_note()
        );
        click(x + 260., 86.);
        delay(80).await;
        wait_for(app, "tag settings", || !a.get_busy()).await;
        capture(app, &folder.join("inbox.jpg"));
        tag_import_check(app, folder, &review_db, &first.id).await;
        accuracy_check(app, folder, &review_db, &first.id, x).await;
        // A generated placement must be reviewable without mixing in the
        // existing tag recommendation or the manual decision above.
        let added = review_db.execute(
            r#"INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,
                target_fingerprint,reference_snapshot,origin,created_at)
                SELECT ?1,id,id,content_hash,'accepted','fixture',
                    '{"prediction":{"engine":"personal-v1","score":0.84}}','automatic','2026-12-01'
                FROM assets a WHERE media_kind='image' AND status='normal'
                  AND import_source IS NOT 'favorite_cover'
                  AND NOT EXISTS(SELECT 1 FROM character_decisions WHERE source_asset_id=a.id)
                  AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id)
                  AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=a.id)
                LIMIT 1"#,
            [first.id.as_str()],
        ).unwrap();
        assert_eq!(added, 1);
        click(x + 366., 86.);
        delay(80).await;
        wait_for(app, "personal classification", || !a.get_busy()).await;
        capture(app, &folder.join("personal-analysis.jpg"));
        click(x + 744., 136.);
        delay(80).await;
        wait_for(app, "personal history", || !a.get_busy()).await;
        assert!(a.get_decision_history(), "{}", a.get_note());
        assert_eq!(a.get_decision_total(), 1);
        assert_eq!(a.get_decision_name(), "하늘");
        capture(app, &folder.join("personal-history.jpg"));
        a.invoke_decide("one".into(), Default::default());
        wait_for(app, "personal undo", || !a.get_busy()).await;
        assert_eq!(a.get_decision_total(), 0, "{}", a.get_note());
        assert!(a.get_note().contains("되돌림 1장"), "{}", a.get_note());
        app.invoke_navigate_back();
        app.set_auto_assets(false);
        return;
    }
    app.invoke_navigate_back();
    wait_for(app, "back to review overview", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "overview");
    app.invoke_navigate_back();
    assert!(app.get_home_open() && o.get_mode().is_empty());
    // Proposals alone must keep the Home entry and open the proposal list.
    crate::home::review_count(app, 0, 1, false);
    app.invoke_open_home_task(task().unwrap() as i32);
    wait_for(app, "Home proposals", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "suggest");
    o.invoke_dismiss();
    app.invoke_navigate_back();
    assert!(!app.get_home_open());
    let opened = Instant::now();
    o.invoke_open("confirm".into(), id.clone());
    wait_for(app, "character confirmation", || !o.get_busy()).await;
    println!("Series to first review photo {:?}", opened.elapsed());
    assert_eq!(o.get_count(), 1, "{}", o.get_problem());
    capture(app, &folder.join("organizer.jpg"));
    o.invoke_run("rejected".into(), -1);
    wait_for(app, "reject suggestion", || !o.get_busy()).await;
    assert!(o.get_undo(), "{}", o.get_problem());
    assert_eq!(o.get_history_count(), 1);
    o.invoke_run("history".into(), -1);
    wait_for(app, "review history", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "history");
    capture(app, &folder.join("review-history.jpg"));
    o.invoke_run("revisit".into(), 0);
    wait_for(app, "revisit judgment", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "revisit");
    o.invoke_run("undo".into(), -1);
    wait_for(app, "undo rejection", || !o.get_busy()).await;
    assert_eq!(o.get_count(), 1, "{}", o.get_problem());
    delay(60).await;
    let last = Instant::now();
    super::desktop_check::click(app, 1000., 668., slint::platform::PointerEventButton::Left);
    wait_for(app, "final judgment", || !o.get_busy()).await;
    assert_eq!(o.get_count(), 0, "{}", o.get_problem());
    assert!(!o.get_transition() && o.get_history_count() == 1);
    println!("Last judgment to summary {:?}", last.elapsed());
    delay(50).await;
    press(app, Key::Return);
    assert!(
        o.get_mode().is_empty(),
        "Enter must close the completed review"
    );
    wait_for(app, "series after review", || {
        !app.get_loading() && !app.get_series_loading() && hub.get_editable()
    })
    .await;
    hub.invoke_edit(first.clone());
    wait_for(app, "edit character", || !promo.get_busy()).await;
    assert!(
        promo.get_ready() && promo.get_editing(),
        "{}",
        promo.get_problem()
    );
    assert_eq!(promo.get_name(), "하늘");
    assert_eq!(promo.get_reference_count(), 0);
    assert_eq!(promo.get_count(), 1);
    wait_for(app, "edit portrait", || {
        promo
            .get_tiles()
            .row_data(0)
            .is_some_and(|t| t.photo.size().width > 0)
    })
    .await;
    capture(app, &folder.join("character-settings.jpg"));
    promo.set_name("푸른 하늘".into());
    promo.set_description("하늘의 첫 모습".into());
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "save edited character", || !promo.get_busy()).await;
    assert!(promo.get_done(), "{}", promo.get_problem());
    promo.invoke_close();
    wait_for(app, "edited series", || {
        !app.get_loading() && !app.get_series_loading() && app.get_folders_ready()
    })
    .await;
    assert_eq!(hub.get_members().row_data(0).unwrap().id, first.id);
    assert_eq!(
        hub.get_members().row_data(0).unwrap().description,
        "하늘의 첫 모습"
    );
    assert_eq!(hub.get_members().row_data(0).unwrap().name, "푸른 하늘");
    capture(app, &folder.join("series-sidebar.jpg"));
    let click =
        |x, y| super::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    let panel = app.global::<super::Classification>();
    click(880., 26.);
    wait_for(app, "V3 character panel", || panel.get_opened() && promo.get_ready()).await;
    assert_eq!(panel.get_mode(), "character");
    promo.set_name("임시 이름".into());
    panel.invoke_run("tab".into(), 2);
    assert_eq!(panel.get_mode(), "groups");
    panel.invoke_run("tab".into(), 1);
    assert_eq!(promo.get_name(), "임시 이름");
    panel.invoke_run("tab".into(), 2);
    panel.set_create("주인공".into());
    panel.invoke_run("group-create".into(), -1);
    wait_for(app, "V3 group created", || !panel.get_busy()).await;
    assert!(
        panel.get_groups().iter().any(|g| g.name == "주인공"),
        "{}",
        panel.get_feedback()
    );
    assert!(promo.get_groups().iter().any(|name| name == "주인공"));
    capture(app, &folder.join("classification-groups.jpg"));
    panel.invoke_run("close".into(), -1);
    let group_ready_after_save = || {
        !hub.get_saving()
            && hub.get_dialog().is_empty()
            && !app.get_loading()
            && !app.get_series_loading()
            && app.get_folders_ready()
    };
    wait_for(app, "empty group", group_ready_after_save).await;
    let group = hub.get_groups().row_data(0).unwrap();
    // Before a first member joins, the bucket is the group's only destination.
    app.invoke_open_find();
    commit(app, "주인공 기타");
    press(app, Key::Return);
    wait_for(app, "Extras-only group", || {
        !app.get_find_open() && !app.get_loading()
    })
    .await;
    assert_eq!(hub.get_current().id, group.id);
    hub.invoke_back();
    wait_for(app, "return to series", || {
        !app.get_loading() && hub.get_filter() == "all"
    })
    .await;
    hub.invoke_manage(hub.get_members().row_data(0).unwrap());
    save(app, "group-add", &first.id, &group.id).await;
    wait_for(app, "series group cover", || {
        hub.get_cards()
            .iter()
            .any(|r| r.id == group.id && r.cover.size().width > 0)
    })
    .await;
    capture(app, &folder.join("series-shelf.jpg"));
    click(app.get_sidebar_width() + 145., 73.);
    wait_for(app, "series people", || {
        hub.get_directory() && hub.get_visible_members().row_count() > 0
    })
    .await;
    capture(app, &folder.join("series-people.jpg"));
    press(app, Key::Escape);
    assert!(!hub.get_directory());
    let expanded = app.get_grid_height();
    let scroll = (app.get_total_height() - app.get_unobscured_height()).clamp(0., 300.);
    app.invoke_scroll_to(300.);
    delay(160).await;
    assert_eq!(app.get_grid_height(), expanded);
    assert_eq!(app.get_offset(), scroll);
    capture(app, &folder.join("series-scrolled.jpg"));
    app.invoke_scroll_to(0.);
    assert_eq!(app.get_grid_height(), expanded);
    hub.invoke_classify_batch(
        slint::ModelRc::new(slint::VecModel::from(vec![0i32])),
        "classify".into(),
    );
    wait_for(app, "V3 destinations", || panel.get_opened() && !panel.get_busy()).await;
    assert_eq!(panel.get_mode(), "move");
    assert!(
        panel.get_people().row_count() > 0,
        "{}",
        panel.get_feedback()
    );
    capture(app, &folder.join("classification-move.jpg"));
    panel.invoke_run("new".into(), -1);
    wait_for(app, "V3 selection draft", || promo.get_ready()).await;
    assert_eq!(promo.get_count(), 1);
    capture(app, &folder.join("classification-character.jpg"));
    panel.invoke_run("close".into(), -1);
    let group_ready = || {
        hub.get_cards()
            .iter()
            .any(|r| r.id == group.id && r.cover.size().width > 0)
    };
    assert!(group_ready());
    hub.invoke_close();
    hub.invoke_select("unclassified".into(), "".into());
    assert!(group_ready(), "filter cleared the visible group cover");
    wait_for(app, "unclassified tab", || {
        !app.get_loading() && hub.get_filter() == "unclassified"
    })
    .await;
    assert_eq!(app.get_total(), hub.get_unclassified());
    assert!(group_ready(), "unclassified view lost unchanged group art");
    capture(app, &folder.join("series-unclassified.jpg"));
    assert_eq!(hub.get_confirmed() + hub.get_estimated() + hub.get_unclassified(), hub.get_total());
    app.set_info_open(true);
    app.invoke_choose(0, false, false);
    wait_for(app, "unclassified inspector", || {
        app.get_facts_owner() == 0 && app.get_facts().class_state == "unclassified"
    }).await;
    capture(app, &folder.join("series-inspector.jpg"));
    hub.invoke_classify("extra".into());
    wait_for(app, "background placement", || {
        !hub.get_saving() && !app.get_loading() && !app.get_series_loading() && hub.get_can_undo()
    }).await;
    assert_eq!(hub.get_extras(), 1);
    app.set_info_open(false);
    hub.invoke_select("extras".into(), "".into());
    wait_for(app, "background filter", || !app.get_loading() && hub.get_filter() == "extras").await;
    assert_eq!(app.get_total(), 1);
    hub.invoke_classify("undo".into());
    wait_for(app, "undo background", || {
        !hub.get_saving() && !app.get_loading() && !app.get_series_loading() && hub.get_extras() == 0
    }).await;
    hub.invoke_select("all".into(), "".into());
    wait_for(app, "series scope reset", || {
        !app.get_loading() && hub.get_filter() == "all"
    })
    .await;
    assert_eq!(app.get_total(), hub.get_total());
    hub.invoke_select("group".into(), group.id.clone());
    wait_for(app, "group gallery", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    assert_eq!(hub.get_current().id, group.id);
    capture(app, &folder.join("sidebar-group.jpg"));
    assert_eq!(app.get_total(), 1);
    assert_eq!(hub.get_current().count, 1);
    let before = app.get_grid_height();
    wait_for(app, "parent thumbnails", || {
        app.get_previews().iter().any(|img| img.size().width > 0)
    })
    .await;
    hub.invoke_select("character".into(), first.id.clone());
    let during = app.get_grid_height();
    capture(app, &folder.join("character-transition.jpg"));
    wait_for(app, "character gallery", || !app.get_loading()).await;
    assert_eq!(
        before, during,
        "the outgoing grid moved before the character page arrived"
    );
    assert!(app.get_previews().row_data(0).unwrap().size().width > 0);
    println!(
        "Stable character transition, grid height {before}/{during}/{}",
        app.get_grid_height()
    );
    assert_eq!(app.get_total(), 1);
    capture(app, &folder.join("series-member.jpg"));
    select();
    save(app, "reference-add", &first.id, "selected").await;
    hub.invoke_edit(hub.get_current());
    wait_for(app, "current character", || !promo.get_busy()).await;
    assert!(promo.get_ready(), "{}", promo.get_problem());
    assert_eq!(promo.get_reference_count(), 1);
    assert_eq!(promo.get_group_name(), group.name);
    promo.invoke_run("manage".into(), -1);
    assert_eq!(hub.get_dialog(), "character", "{}", promo.get_problem());
    wait_for(app, "reference thumbnail", || {
        hub.get_refs().iter().any(|r| r.cover.size().width > 0)
    })
    .await;
    capture(app, &folder.join("character-reference.jpg"));
    hub.invoke_view_reference(0);
    wait_for(app, "reference viewer", || {
        app.get_post_mode() && app.get_loaded() == 0
    })
    .await;
    app.invoke_close_viewer();
    assert!(!app.get_post_mode() && hub.get_dialog() == "character");
    assert_eq!(hub.get_target().id, first.id);
    app.invoke_navigate_back();
    assert!(hub.get_dialog().is_empty());
    hub.invoke_back();
    wait_for(app, "parent group", || !app.get_loading()).await;
    assert_eq!(hub.get_current().id, group.id);
    hub.invoke_select("unclassified".into(), "".into());
    wait_for(app, "unclassified", || !app.get_loading()).await;
    assert!(app.get_total() > 0 && app.get_total() == hub.get_unclassified());
    select();
    save(app, "exclude", "", "").await;
    hub.invoke_select("excluded".into(), "".into());
    wait_for(app, "excluded", || !app.get_loading()).await;
    assert_eq!(app.get_total(), 1);
    assert_eq!(app.get_total(), hub.get_excluded());
    select();
    save(app, "include", "", "").await;
    assert_eq!(hub.get_excluded(), 0);
    assert_eq!(hub.get_filter(), "unclassified");
    wait_for(app, "restored selection", || !app.get_loading()).await;
    select();
    save(app, "manual", "", "바다").await;
    let next = hub.get_members().iter().find(|m| m.name == "바다").unwrap();
    hub.invoke_manage(next.clone());
    save(app, "group-add", &next.id, &group.id).await;
    let actions = app.global::<super::AssetActions>();
    assert!(actions.get_can_undo() && actions.get_undo_ids().row_count() == 0);
    capture(app, &folder.join("group-undo.jpg"));
    actions.invoke_undo();
    wait_for(app, "undo join", group_ready_after_save).await;
    let grouped = || {
        hub.get_members()
            .iter()
            .filter(|r| r.group_id == group.id)
            .map(|r| r.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(grouped(), [first.id.clone()]);
    assert!(!actions.get_can_undo());
    save(app, "group-add", &next.id, &group.id).await;
    let order = grouped();
    assert_eq!(order, [first.id.clone(), next.id.clone()]);
    save(app, "group-remove", &first.id, &group.id).await;
    assert_eq!(grouped(), [next.id.clone()]);
    actions.invoke_undo();
    wait_for(app, "restore first member", group_ready_after_save).await;
    assert_eq!(grouped(), order);
    save(app, "group-remove", &next.id, &group.id).await;
    review_db
        .execute(
            "UPDATE character_groups SET revision=revision+1 WHERE id=?1",
            [group.id.as_str()],
        )
        .unwrap();
    actions.invoke_undo();
    wait_for(app, "reject changed group", || {
        !hub.get_saving() && actions.get_message().contains("목록이 변경")
    })
    .await;
    assert_eq!(grouped(), [first.id.clone()]);
    save(app, "group-add", &next.id, &group.id).await;
    println!("Undo joins, restore prior member order and reject updated group passed");
    hub.invoke_select("all".into(), "".into());
    wait_for(app, "two member cover", || {
        !app.get_loading()
            && hub.get_cards().iter().any(|r| {
                r.id == group.id
                    && r.mosaic.row_count() == 2
                    && r.mosaic.iter().all(|i| i.size().width > 0)
            })
    })
    .await;
    assert_eq!(
        hub.get_cards()
            .iter()
            .find(|r| r.id == group.id)
            .unwrap()
            .count,
        2
    );
    capture(app, &folder.join("series-group.jpg"));

    let edit_group = |id: &str| {
        let card = hub.get_cards().iter().find(|r| r.id == id).unwrap();
        hub.invoke_manage(card);
        assert_eq!(hub.get_dialog(), "group");
    };
    let toggle_pair = || {
        for id in [&first.id, &next.id] {
            let i = hub
                .get_group_choices()
                .iter()
                .position(|r| r.id == *id)
                .unwrap();
            hub.invoke_toggle_member(i as i32);
        }
    };
    // Unchecking the last members keeps this group's separate Extras bucket.
    edit_group(group.id.as_str());
    assert_eq!(hub.get_group_count(), 2);
    toggle_pair();
    assert_eq!(hub.get_group_count(), 0);
    press(app, Key::Return);
    wait_for(app, "remove both members", group_ready_after_save).await;
    assert!(hub.get_members().iter().all(|r| r.group_id.is_empty()));
    assert!(hub.get_groups().iter().any(|r| r.id == group.id));
    hub.invoke_ask("group-create".into());
    delay(50).await;
    commit(app, "임시 그룹");
    toggle_pair();
    assert_eq!(hub.get_group_count(), 2);
    capture(app, &folder.join("group-create-members.jpg"));
    press(app, Key::Return);
    wait_for(app, "create populated group", group_ready_after_save).await;
    let temporary = hub
        .get_groups()
        .iter()
        .find(|r| r.name == "임시 그룹")
        .unwrap();
    assert_eq!(
        hub.get_members()
            .iter()
            .filter(|r| r.group_id == temporary.id)
            .count(),
        2
    );
    edit_group(group.id.as_str());
    assert_eq!(hub.get_group_choices().row_count(), 0);
    hub.invoke_close();
    edit_group(temporary.id.as_str());
    hub.invoke_ask("group-delete".into());
    save(app, "group-delete", temporary.id.as_str(), "").await;
    edit_group(group.id.as_str());
    delay(50).await;
    toggle_pair();
    capture(app, &folder.join("group-edit-members.jpg"));
    press(app, Key::Return);
    wait_for(app, "edit members without renaming", group_ready_after_save).await;
    assert_eq!(
        hub.get_members()
            .iter()
            .filter(|r| r.group_id == group.id)
            .count(),
        2
    );
    println!(
        "Group creation, member editing, Extras retention and exclusion of other groups passed"
    );
    hub.invoke_select("group".into(), group.id.clone());
    wait_for(app, "open group before dragging", || {
        group_ready_after_save() && hub.get_current().id == group.id && app.get_grid_settled()
    })
    .await;
    let card_x = |id: &str| {
        app.get_sidebar_width()
            + 16.
            + 82.
                * hub
                    .get_deck()
                    .iter()
                    .position(|i| hub.get_cards().row_data(i as usize).unwrap().id == id)
                    .unwrap() as f32
    };
    let x1 = card_x(first.id.as_str());
    let x2 = card_x(next.id.as_str());
    super::desktop_check::drag_folder(app, (x1 + 40., 142.), (x2 + 64., 142.), true).await;
    wait_for(app, "reorder within group", group_ready_after_save).await;
    assert_eq!(grouped(), [next.id.clone(), first.id.clone()]);
    async fn carry(app: &Trial, start: f32, x: f32, y: f32, path: &std::path::Path) {
        let button = slint::platform::PointerEventButton::Left;
        let window = app.window();
        let position = slint::LogicalPosition::new(start, if y > 90. { 184. } else { 142. });
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        delay(310).await;
        let position = slint::LogicalPosition::new(x, y);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        delay(60).await;
        capture(app, path);
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        delay(80).await;
    }
    carry(
        app,
        card_x(next.id.as_str()) + 40.,
        card_x(next.id.as_str()) + 40.,
        74.,
        &folder.join("group-lift-out.jpg"),
    )
    .await;
    wait_for(app, "drop in series", group_ready_after_save).await;
    assert_eq!(grouped(), [first.id.clone()]);
    assert_eq!(hub.get_filter(), "all");
    assert!(actions.get_can_undo());
    carry(
        app,
        card_x(next.id.as_str()) + 40.,
        app.get_sidebar_width() + 64.,
        113.,
        &folder.join("group-drop-in.jpg"),
    )
    .await;
    wait_for(app, "drop on group", group_ready_after_save).await;
    assert_eq!(grouped(), order);
    assert!(actions.get_can_undo());
    println!("Filmstrip reordering, group exit and group entry with a pointer passed");
    // One new photo, two possible identities. Switching the selected person
    // and holding the whole photo must leave both decisions pending.
    let photo: String = review_db
        .query_row(
            "SELECT id FROM assets a WHERE status='normal' AND media_kind='image'
         AND a.import_source IS NOT 'favorite_cover'
         AND NOT EXISTS(SELECT 1 FROM asset_classifications c WHERE c.asset_id=a.id)
         AND NOT EXISTS(SELECT 1 FROM character_decisions d WHERE d.source_asset_id=a.id)
         ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    for target in [&first.id, &next.id] {
        review_db
            .execute(
                "INSERT INTO character_tagger_candidates
            SELECT ?1,id,content_hash,'recommendation',0.94,0.2,'now' FROM assets WHERE id=?2",
                [target.as_str(), &photo],
            )
            .unwrap();
    }
    o.invoke_open("confirm".into(), id.clone());
    wait_for(app, "grouped review", || {
        !o.get_busy() && o.get_people().row_count() == 2
    })
    .await;
    assert_eq!(o.get_count(), 1);
    let original = o.get_target();
    o.invoke_run("person".into(), 1);
    wait_for(app, "change review candidate", || {
        !o.get_busy() && o.get_target() != original
    })
    .await;
    assert!(o.get_moves_series() && o.get_main().size().width > 0);
    capture(app, &folder.join("photo-review.jpg"));
    // Hold the response in the fixture so the warning can be inspected
    // before, during and just after a slow save, without moving the asset.
    o.set_saving(true);
    o.set_busy(true);
    delay(100).await;
    capture(app, &folder.join("review-early.jpg"));
    delay(350).await;
    capture(app, &folder.join("review-saving.jpg"));
    o.set_saving(false);
    o.set_busy(false);
    delay(40).await;
    capture(app, &folder.join("review-hold.jpg"));
    delay(250).await;
    capture(app, &folder.join("review-ready.jpg"));
    press(app, Key::DownArrow);
    wait_for(app, "hold review photo", || {
        !o.get_busy() && o.get_count() == 0
    })
    .await;
    assert_eq!(o.get_held(), 1);
    assert_eq!(o.get_history_count(), 0);
    o.invoke_dismiss();
    assert_eq!(
        review_db
            .execute(
                "DELETE FROM character_tagger_candidates WHERE asset_id=?1",
                [&photo]
            )
            .unwrap(),
        2
    );
    // A named candidate on an already assigned image belongs in the deferred list.
    review_db
        .execute_batch(
            "INSERT INTO tagger_character_vocabulary VALUES('pixai','willow_(reverse:1999)');
         INSERT INTO asset_tagger_coverage SELECT id,'pixai' FROM assets WHERE status='normal';
         INSERT INTO asset_tagger_character_scores
            SELECT asset_id,'pixai','willow_(reverse:1999)',0.94 FROM asset_classifications
            GROUP BY asset_id HAVING count(*)=1 LIMIT 1;",
        )
        .unwrap();
    o.invoke_open("suggest".into(), id.clone());
    wait_for(app, "suggestions", || !o.get_busy()).await;
    o.invoke_run("discover".into(), -1);
    let d = app.global::<super::Discovery>();
    wait_for(app, "discovery inbox", || !d.get_busy()).await;
    assert!(
        d.get_open() && o.get_mode().is_empty(),
        "{}",
        o.get_problem()
    );
    assert_eq!(d.get_held(), 1, "{}", d.get_problem());
    d.invoke_run("tab".into(), 1);
    assert!(d.get_available() && d.get_count() == 1);
    wait_for(app, "discovery photo", || {
        d.get_photos().iter().any(|p| p.photo.size().width > 0)
    })
    .await;
    capture(app, &folder.join("discovery.jpg"));
    app.invoke_navigate_back();
    assert!(!d.get_open());
    // Reuse the discovered tag before linking it. Canceling a proposal must
    // leave it available for the manual tag link below.
    o.invoke_proposal(
        id.clone(),
        app.get_folder_name(),
        "willow_(reverse:1999)".into(),
        false,
    );
    wait_for(app, "suggested character form", || !o.get_busy()).await;
    assert_eq!(o.get_mode(), "preview", "{}", o.get_problem());
    assert!(o.get_outside());
    wait_for(app, "suggested character grid", || {
        !o.get_busy()
            && o.get_candidates()
                .iter()
                .any(|row| row.photo.size().width > 0)
    })
    .await;
    o.invoke_run("portrait".into(), 0);
    wait_for(app, "suggested portrait", || !o.get_busy()).await;
    assert_eq!(o.get_portrait(), 0, "{}", o.get_problem());
    assert!(o.get_candidates().row_data(0).unwrap().checked);
    capture(app, &folder.join("suggested-character.jpg"));
    o.invoke_dismiss();
    review_db.execute("INSERT INTO character_target_tagger_tags(target_id,tag) VALUES(?1,'willow_(reverse:1999)')", [first.id.as_str()]).unwrap();
    hub.invoke_manage(hub.get_members().iter().find(|r| r.id == first.id).unwrap());
    hub.invoke_tag_action("open".into(), -1);
    wait_for(app, "tag links", || !hub.get_tag_loading()).await;
    assert_eq!(
        hub.get_linked_tags().row_count(),
        1,
        "{}",
        hub.get_problem()
    );
    capture(app, &folder.join("tag-links.jpg"));
    hub.invoke_tag_action("unlink".into(), 0);
    if hub.get_confirm_tag() == 0 {
        hub.invoke_tag_action("confirm".into(), 0);
    }
    wait_for(app, "tag unlinked", || !hub.get_tag_loading()).await;
    assert_eq!(
        hub.get_excluded_tags().row_count(),
        1,
        "{}",
        hub.get_problem()
    );
    hub.invoke_tag_action("relink".into(), 0);
    wait_for(app, "tag restored", || !hub.get_tag_loading()).await;
    assert_eq!(
        hub.get_linked_tags().row_count(),
        1,
        "{}",
        hub.get_problem()
    );
    hub.invoke_tag_action("close".into(), -1);
    hub.invoke_close();

    let actions = app.global::<super::AssetActions>();
    let rows = || slint::ModelRc::new(slint::VecModel::from(vec![0i32]));
    hub.invoke_select("character".into(), next.id.clone());
    wait_for(app, "character source", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    assert_eq!(app.get_total(), 1);
    app.set_info_open(true);
    app.invoke_choose(0, false, false);
    wait_for(app, "character actions", || app.get_facts_owner() == 0).await;
    assert!(app
        .get_facts()
        .characters
        .iter()
        .any(|link| link.id == next.id && !link.reference));
    delay(260).await;
    capture(app, &folder.join("series-actions.jpg"));
    let inspector = app.global::<crate::InspectorData>();
    let rated = app.get_facts().class_asset;
    inspector.invoke_rate(rated.clone(), 4);
    app.invoke_open_find();
    commit(app, "별점 4점 이상");
    wait_for(app, "scoped rating preview", || {
        app.get_find_previews().row_count() == 1
    })
    .await;
    assert_eq!(app.get_find_rows().row_data(0).unwrap().count, 1);
    capture(app, &folder.join("find-score.jpg"));
    press(app, Key::Escape);
    inspector.invoke_rate(rated, 4);
    actions.invoke_begin("folder-move".into(), rows());
    wait_for(app, "folder destination palette", || {
        !actions.get_busy() && actions.get_names().row_count() > 0
    })
    .await;
    capture(app, &folder.join("move-palette.jpg"));
    press(app, Key::Escape);
    assert!(actions.get_op().is_empty());
    assert_eq!(app.get_facts_index(), 0);
    panel.invoke_start(rows(), next.id.clone());
    wait_for(app, "replacement list", || panel.get_opened() && !panel.get_busy()).await;
    assert!(panel.get_correcting() && !panel.get_wide(), "{}", panel.get_feedback());
    assert_eq!(panel.get_source(), next.name);
    capture(app, &folder.join("replace-picker.jpg"));
    panel.invoke_run("group-extra".into(), -1);
    assert_eq!(panel.get_overlay(), "confirm");
    capture(app, &folder.join("replace-confirm.jpg"));
    press(app, Key::Escape);
    assert!(panel.get_opened() && panel.get_overlay().is_empty());
    panel.invoke_run("group-extra".into(), -1);
    panel.invoke_run("confirm".into(), -1);
    wait_for(app, "move to extras", || {
        !panel.get_opened() && !app.get_loading() && !app.get_series_loading()
    })
    .await;
    app.set_info_open(false);
    assert_eq!(hub.get_extras(), 0);
    hub.invoke_select("group".into(), group.id.clone());
    wait_for(app, "legacy bucket group", || !app.get_loading()).await;
    let legacy = hub.get_cards().iter().find(|r| r.kind=="extras").unwrap();
    hub.invoke_select("extras".into(), legacy.id);
    wait_for(app, "extras bucket", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    assert_eq!(hub.get_current().kind, "extras");
    assert_eq!(app.get_total(), 1);
    // Search must select this group's own bucket, not the combined Extras tab.
    let bucket = hub.get_current().id;
    app.invoke_open_find();
    commit(app, "주인공 기타");
    press(app, Key::Return);
    wait_for(app, "group Extras search", || {
        !app.get_find_open() && !app.get_loading()
    })
    .await;
    assert_eq!(hub.get_filter(), format!("target:{bucket}"));
    assert_eq!(hub.get_current().group_id, group.id);
    assert_eq!(app.get_total(), 1);
    hub.invoke_promote(rows());
    wait_for(app, "promotion", || !promo.get_busy()).await;
    assert!(promo.get_ready(), "{}", promo.get_problem());
    promo.set_name("새별".into());
    wait_for(app, "promotion photo", || {
        promo.get_tiles().iter().any(|t| t.photo.size().width > 0)
    })
    .await;
    capture(app, &folder.join("promotion.jpg"));
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "new character", || {
        !promo.get_busy() && !promo.get_saving()
    })
    .await;
    assert!(promo.get_done(), "{}", promo.get_problem());
    assert_eq!(promo.get_moved(), 1);
    assert!(!promo.get_recognition());
    capture(app, &folder.join("promotion-result.jpg"));
    promo.invoke_run("visit".into(), -1);
    wait_for(app, "promoted character", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    assert_eq!(hub.get_current().name, "새별");
    assert_eq!(hub.get_extras(), 0);
    assert_eq!(app.get_total(), 1);

    hub.invoke_select("all".into(), "".into());
    wait_for(app, "series picker scope", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    let index = (0..app.get_total())
        .find(|&i| actions.invoke_asset_id(i) == asset)
        .unwrap();
    panel.invoke_start(
        slint::ModelRc::new(slint::VecModel::from(vec![index])),
        "".into(),
    );
    wait_for(app, "character picker", || panel.get_opened() && !panel.get_busy()).await;
    assert!(!panel.get_correcting(), "{}", panel.get_feedback());
    capture(app, &folder.join("character-picker.jpg"));
    // Nobody has this name in any series, so Enter starts a new character.
    panel.set_query("여울".into());
    panel.invoke_run("filter".into(), -1);
    panel.invoke_run("enter".into(), -1);
    wait_for(app, "picker draft", || promo.get_ready() && !promo.get_busy()).await;
    assert_eq!(promo.get_name(), "여울");
    promo.invoke_run("clear".into(), -1);
    capture(app, &folder.join("character-create.jpg"));
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "create from picker", || {
        !panel.get_opened()
            && !app.get_loading()
            && !app.get_series_loading()
            && hub.get_members().iter().any(|m| m.name == "여울")
    })
    .await;
    let made = hub.get_members().iter().find(|m| m.name == "여울").unwrap();
    hub.invoke_select("character".into(), made.id.clone());
    wait_for(app, "created character", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    assert_eq!(app.get_total(), 1);
    // Unlinking applies at once and can be undone.
    for undo in [true, false] {
        panel.invoke_start(rows(), made.id.clone());
        wait_for(app, "remove character link", || panel.get_opened() && !panel.get_busy()).await;
        panel.invoke_run("unlink".into(), -1);
        wait_for(app, "link removed", || {
            !panel.get_opened() && !app.get_loading() && !app.get_series_loading() && app.get_total() == 0
        })
        .await;
        if undo {
            assert!(actions.get_batch_undo());
            panel.invoke_run("undo".into(), -1);
            wait_for(app, "link restored", || {
                !app.get_loading() && !app.get_series_loading() && app.get_total() == 1
            })
            .await;
        }
    }
    assert_eq!(app.get_total(), 0);

    manager.invoke_open(
        false,
        id.clone(),
        folder_row.name.clone(),
        "".into(),
        "".into(),
        false,
        false,
        40.,
        200.,
    );
    manager.invoke_action("container".into());
    wait_for(app, "container preview", || !manager.get_converting()).await;
    assert_eq!(manager.get_op(), "container");
    let targets = manager.get_convert_rows().row_count();
    assert!(targets > 0, "{}", manager.get_problem());
    manager.invoke_convert("destination".into(), 0);
    manager.set_child_name("새 시리즈".into());
    capture(app, &folder.join("container-destination.jpg"));
    manager.invoke_convert("child".into(), -1);
    wait_for(app, "conversion destination", || {
        !manager.get_converting() && !manager.get_saving() && app.get_folders_ready()
    })
    .await;
    assert!(
        manager.get_problem().is_empty(),
        "{}",
        manager.get_problem()
    );
    for i in 1..targets {
        manager.invoke_convert("destination".into(), i as i32);
        manager.invoke_convert("choose".into(), 0);
    }
    wait_for(app, "conversion effects", || !manager.get_converting()).await;
    assert!(manager.get_convert_ready(), "{}", manager.get_problem());
    capture(app, &folder.join("container-preview.jpg"));
    manager.invoke_cancel();
    assert!(app
        .get_folders()
        .iter()
        .any(|f| f.series && f.name == "새 시리즈"));
    assert_eq!(app.get_series_id(), id);
    let parent = app
        .get_folders()
        .iter()
        .find(|f| f.depth == 0 && !f.series && !f.originals)
        .unwrap();
    app.invoke_visit(2, parent.id.clone(), parent.name);
    wait_for(app, "series parent", || !app.get_loading()).await;
    manager.invoke_new_series(parent.id.clone());
    assert_eq!(manager.get_op(), "new-series");
    manager.set_value("두 번째 이야기".into());
    capture(app, &folder.join("create-series.jpg"));
    manager.invoke_submit();
    wait_for(app, "child series", || {
        !manager.get_saving()
            && !app.get_loading()
            && app.get_folders_ready()
            && !app.get_series_loading()
    })
    .await;
    assert_eq!(
        app.get_folder_name(),
        "두 번째 이야기",
        "{}",
        manager.get_problem()
    );
    assert_eq!(app.get_folder_id(), app.get_series_id());
    assert!(hub.get_editable());
    creation_check(app, folder).await;
    wait_for(app, "series search folders", || app.get_folders_ready()).await;
    let other_series = app.get_series_id();
    let other_group = hub.get_groups().row_data(0).unwrap();
    let window = app.window();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    window.dispatch_event(WindowEvent::KeyPressed { text: "q".into() });
    window.dispatch_event(WindowEvent::KeyReleased { text: "q".into() });
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });
    assert!(app.get_find_open());
    press(app, Key::Tab);
    press(app, Key::Tab);
    commit(app, "푸른하늘");
    wait_for(app, "same name across series", || !app.get_find_loading()).await;
    let matches = app.get_find_rows();
    assert_eq!(app.get_find_range(), 2);
    assert_eq!(matches.iter().filter(|row| row.character).count(), 2);
    assert_eq!(matches.row_data(2).unwrap().kind, 1); // Global title search follows the people.
    let here = matches.row_data(0).unwrap();
    let there = matches.row_data(1).unwrap();
    assert_eq!(here.name, there.name);
    assert!(here.detail.contains("두 번째 이야기 › 주인공"));
    assert!(there.detail.contains(folder_row.name.as_str()) && there.detail.contains("주인공"));
    press(app, Key::DownArrow);
    capture(app, &folder.join("find-characters.jpg"));
    press(app, Key::Return);
    let arrived = || !app.get_find_open() && !app.get_loading() && !app.get_series_loading();
    wait_for(app, "character in the other series", arrived).await;
    assert_eq!(app.get_series_id(), id);
    assert_eq!(hub.get_current().id, first.id);
    assert!(app.get_total() > 0 && app.get_total() == hub.get_current().count);
    capture(app, &folder.join("find-character-gallery.jpg"));
    app.set_info_open(true);
    app.invoke_navigate_back();
    assert!(!app.get_info_open());
    assert_eq!(hub.get_current().id, first.id);
    app.invoke_navigate_back();
    wait_for(app, "parent group after search", arrived).await;
    assert_eq!(hub.get_current().id, group.id);
    app.invoke_open_find();
    commit(app, "두번째이야기 ㅈㅇㄱ");
    press(app, Key::Return);
    wait_for(app, "qualified group search", arrived).await;
    assert_eq!(app.get_series_id(), other_series);
    assert_eq!(hub.get_current().id, other_group.id);
    assert_eq!(app.get_total(), 12);
    {
        let editor = crate::home_notes::Editor::for_assets(&folder.join("asset-edits")).unwrap();
        let portraits = editor
            .inner
            .pc_work(
                "favorite-files",
                "",
                serde_json::json!({"series":id.as_str(),"target":first.id.as_str()}),
            )
            .unwrap();
        assert!(!portraits["images"].as_array().unwrap().is_empty());
    }
    app.invoke_show_works();
    crate::work_editor::check_favorite_folder(app, &id, &first.id);
    wait_for(app, "favorite to linked character gallery", arrived).await;
    assert!(!app.get_works_open());
    assert_eq!(app.get_series_id(), id);
    assert_eq!(hub.get_current().id, first.id);
    assert_eq!(app.get_total(), hub.get_current().count);
    app.set_preferred_info(true);
    app.set_info_open(true);
    let branch = app
        .get_folders()
        .iter()
        .find(|f| f.id == parent.id)
        .unwrap();
    app.invoke_visit(2, branch.id, branch.name);
    assert!(hub.get_overview_pending() && hub.get_retain_shelf());
    capture(app, &folder.join("parent-transition.jpg"));
    wait_for(app, "all pictures under the parent series folder", || {
        arrived() && hub.get_cross() && hub.get_cards().iter().any(|c| c.owner_id == other_series)
    })
    .await;
    assert!(!app.get_direct_only());
    assert_eq!(app.get_total(), branch.count);
    let parent_grid_height = app.get_grid_height();
    let parent_strip = || {
        assert!(hub.get_cross());
        assert!(hub.get_cards().iter().any(|c| c.owner_id == other_series));
        assert_eq!(app.get_grid_height(), parent_grid_height);
    };
    capture(app, &folder.join("series-parent.jpg"));
    super::desktop_check::click(
        app,
        app.get_workspace_rail() + 164.,
        73.,
        slint::platform::PointerEventButton::Left,
    );
    parent_strip();
    wait_for(app, "direct pictures in a series parent", || {
        arrived() && app.get_direct_only()
    })
    .await;
    parent_strip();
    assert!(app.get_total() < branch.count);
    capture(app, &folder.join("series-parent-direct.jpg"));
    app.invoke_browse(app.get_query(), app.get_favorite(), app.get_oldest(), 0);
    wait_for(app, "refresh direct pictures", arrived).await;
    assert!(app.get_direct_only());
    parent_strip();
    super::desktop_check::click(
        app,
        app.get_workspace_rail() + 54.,
        73.,
        slint::platform::PointerEventButton::Left,
    );
    wait_for(app, "restore descendant pictures", || {
        arrived() && !app.get_direct_only() && app.get_total() == branch.count
    })
    .await;
    parent_strip();
    app.invoke_visit(5, "0".into(), Default::default());
    wait_for(app, "people in all assets", || {
        arrived()
            && hub.get_cross()
            && hub
                .get_cards()
                .iter()
                .any(|c| c.id == first.id && c.owner_id == id)
    })
    .await;
    delay(260).await;
    assert!(hub.get_group_name().is_empty());
    capture(app, &folder.join("all-assets.jpg"));
    // Check the synchronous start of the same refresh used after edits, even
    // when the temporary catalog is fast enough to finish between frames.
    let height = app.get_grid_height();
    let people = hub.get_cards().row_count();
    let cover = hub
        .get_cards()
        .iter()
        .find(|c| c.cover.size().width > 0)
        .unwrap()
        .id;
    let revision = hub.get_art_revision();
    app.invoke_reload_assets();
    assert!(app.get_loading() && hub.get_cross());
    assert_eq!(hub.get_cards().row_count(), people);
    assert_eq!(app.get_grid_height(), height);
    capture(app, &folder.join("all-assets-refresh.jpg"));
    wait_for(app, "refreshed character strip", || {
        arrived() && hub.get_art_revision() != revision
    })
    .await;
    assert!(hub
        .get_cards()
        .iter()
        .any(|c| c.id == cover && c.cover.size().width > 0));

    let total = app.get_total();
    for remaining in [total - 1, total] {
        let revision = hub.get_art_revision();
        if remaining < total {
            actions.invoke_begin("trash".into(), rows());
        } else {
            actions.invoke_undo();
        }
        wait_for(app, "character strip during trash and undo", || {
            assert!(hub.get_cross() && hub.get_cards().row_count() == people);
            assert_eq!(app.get_grid_height(), height);
            arrived() && app.get_total() == remaining && hub.get_art_revision() != revision
        })
        .await;
    }
    println!("All Assets character strip retained during refresh, trash and undo");
    // From the viewer, outside any series page. The viewer stays on the image.
    let linked = |asset: &str| -> i64 {
        review_db
            .query_row(
                "SELECT count(*) FROM character_relations WHERE asset_id=?1 AND target_id=?2",
                [asset, first.id.as_str()],
                |r| r.get(0),
            )
            .unwrap()
    };
    let spare = (0..app.get_total())
        .find(|&i| linked(&actions.invoke_asset_id(i)) == 0)
        .unwrap();
    let asset = actions.invoke_asset_id(spare);
    let place = || {
        review_db
            .query_row(
                "SELECT group_concat(classification_id) FROM asset_classifications WHERE asset_id=?1",
                [asset.as_str()],
                |r| r.get::<_, Option<String>>(0),
            )
            .unwrap()
    };
    let before = place();
    app.invoke_open_at(spare);
    app.window()
        .dispatch_event(WindowEvent::KeyPressed { text: "c".into() });
    wait_for(app, "viewer assignment", || panel.get_opened() && !panel.get_busy()).await;
    assert!(panel.get_wide(), "{}", panel.get_feedback());
    delay(200).await;
    capture(app, &folder.join("viewer-assign.jpg"));
    let name: String = review_db
        .query_row(
            "SELECT display_name FROM character_targets WHERE id=?1",
            [first.id.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    panel.set_query(name.into());
    panel.invoke_run("filter".into(), -1);
    let row = panel.get_people().iter().position(|p| p.id == first.id).unwrap();
    panel.invoke_run("assign".into(), row as i32);
    wait_for(app, "viewer assignment saved", || !panel.get_opened()).await;
    assert_eq!(app.get_current(), spare);
    assert_eq!(linked(&asset), 1);
    delay(200).await;
    capture(app, &folder.join("viewer-assigned.jpg"));
    panel.invoke_run("undo".into(), -1);
    wait_for(app, "viewer assignment undo", || {
        !panel.get_writing() && !actions.get_saving()
    })
    .await;
    assert_eq!((linked(&asset), place()), (0, before));
    app.invoke_close_viewer();
    wait_for(app, "page after viewer assignment", arrived).await;
    println!("Assignment from the viewer, folder move and undo passed");
    hub.set_directory(true);
    capture(app, &folder.join("all-people.jpg"));
    hub.invoke_select("character".into(), first.id.clone());
    assert!(hub.get_departing().row_count() > 0);
    capture(app, &folder.join("people-transition.jpg"));
    wait_for(app, "open character from all assets", arrived).await;
    assert_eq!(app.get_series_id(), id);
    assert_eq!(hub.get_current().id, first.id);
    delay(260).await;
    assert_eq!(hub.get_departing().row_count(), 0);
    capture(app, &folder.join("character-location.jpg"));

    // A group picture has multiple accepted memberships, not shared references.
    let source = hub.get_members().iter().find(|m| m.name == "새별").unwrap();
    let partner = hub.get_members().iter().find(|m| m.name == "여울").unwrap();
    assert_ne!(partner.group_id, hub.get_current().group_id);
    for target in [&first.id, &partner.id] {
        let added = review_db
            .execute(
                "INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,
                    decision,target_fingerprint,reference_snapshot,created_at)
                 SELECT ?1,a.id,a.id,a.content_hash,'accepted','fixture','[]','2026-12-01'
                 FROM character_relations r JOIN assets a ON a.id=r.asset_id
                 WHERE r.target_id=?2 LIMIT 1",
                [target.as_str(), source.id.as_str()],
            )
            .unwrap();
        assert_eq!(added, 1);
    }
    app.invoke_reload_assets();
    wait_for(app, "group picture memberships", arrived).await;
    assert_eq!(hub.get_current().id, first.id);
    let total = app.get_total();
    click(app.get_sidebar_width() + 328., 73.);
    assert!(hub.get_pair_menu());
    wait_for(app, "group pictures", || !hub.get_pair_busy()).await;
    assert!(!hub.get_pair_error());
    capture(app, &folder.join("group-pictures.jpg"));
    let pos = hub
        .get_pairs()
        .iter()
        .position(|m| m.id == partner.id)
        .unwrap();
    let expected = hub.get_pairs().row_data(pos).unwrap().count;
    assert!(expected > 0 && expected < total);
    for _ in 0..=pos {
        press(app, Key::DownArrow);
    }
    press(app, Key::Return);
    wait_for(app, "apply group pictures", arrived).await;
    assert_eq!(hub.get_together(), partner.id);
    assert_eq!(app.get_total(), expected);
    capture(app, &folder.join("group-pictures-filter.jpg"));
    click(app.get_sidebar_width() + 548., 73.);
    wait_for(app, "clear group pictures", arrived).await;
    assert!(hub.get_together().is_empty());
    assert_eq!(app.get_total(), total);
    super::desktop_check::click(
        app,
        card_x(&source.id) + 36.,
        130.,
        slint::platform::PointerEventButton::Right,
    );
    wait_for(app, "person context menu", || {
        hub.get_pair_menu() && !hub.get_pair_busy()
    })
    .await;
    assert_eq!(hub.get_pairs().row_data(0).unwrap().id, source.id);
    capture(app, &folder.join("group-pictures-context.jpg"));
    press(app, Key::Escape);
    assert!(!hub.get_pair_menu() && hub.get_together().is_empty());
    println!("Cross-group picture counts, apply, clear and person context menu passed");
    app.set_preferred_info(false);
    app.set_info_open(false);
    println!("Ctrl+Q character paths, exact galleries, group, Back and Extras passed");
    println!(
        "Series creation, groups, references, exclusions, judgment history and discovery passed"
    );
}

#[cfg(feature = "home-account")]
async fn creation_check(app: &Trial, folder: &std::path::Path) {
    use app_lib::library::{
        models::{
            ImportSource, IngestMediaRequest, IngestOutcome, SimilarityDecision,
            SimilarityDecisionRequest,
        },
        Library,
    };
    let root = folder.join("asset-edits");
    let fixture = Library::open(&root).unwrap();
    for n in 0..12u8 {
        let path = root.join(format!("portrait-{n}.png"));
        image::RgbImage::from_fn(180, 240, |x, y| {
            let c = if (x as i32 - 90).pow(2) + (y as i32 - 90).pow(2) < 1500
                || (x as i32 - 90).pow(2) + (y as i32 - 228).pow(2) < 7400
            {
                88
            } else {
                0
            };
            image::Rgb([40 + n * 10 + c, 50 + y as u8 / 3 + c, 140 - n * 6 + c])
        })
        .save(&path)
        .unwrap();
        let outcome = fixture
            .ingest_media(IngestMediaRequest {
                source_path: path,
                classification_id: Some(app.get_series_id().to_string()),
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
        // The synthetic portraits deliberately share a silhouette.
        if let IngestOutcome::ReviewPending { review_id } = outcome {
            fixture
                .decide_similarity_review(SimilarityDecisionRequest {
                    review_id,
                    decision: SimilarityDecision::KeepBoth,
                })
                .unwrap();
        }
    }
    drop(fixture);
    let promo = app.global::<super::Promotion>();
    app.global::<super::SeriesHub>().invoke_compose(false);
    wait_for(app, "empty draft", || !promo.get_busy()).await;
    assert!(promo.get_ready(), "{}", promo.get_problem());
    // Deliberately match the first series' character and group names.
    promo.set_name("푸른 하늘".into());
    promo.invoke_run("images".into(), -1);
    wait_for(app, "add images", || !promo.get_busy()).await;
    assert_eq!(promo.get_pool().row_count(), 12, "{}", promo.get_problem());
    for i in 0..12 {
        promo.invoke_run("choose".into(), i);
    }
    promo.invoke_run("append".into(), -1);
    wait_for(app, "connected images", || !promo.get_busy()).await;
    assert_eq!(promo.get_reference_count(), 8, "{}", promo.get_problem());
    wait_for(app, "draft thumbnails", || {
        promo.get_tiles().iter().all(|t| t.photo.size().width > 0)
    })
    .await;
    promo.set_group_input("주인공".into());
    promo.invoke_run("new-group".into(), -1);
    capture(app, &folder.join("character-recommendation.jpg"));
    promo.invoke_run("zoom".into(), 1);
    capture(app, &folder.join("character-zoom.jpg"));
    promo.invoke_run("cover".into(), 1);
    promo.invoke_back();
    promo.invoke_run("clear".into(), -1);
    for i in 2..7 {
        promo.invoke_run("reference".into(), i);
    }
    assert!(promo.get_enough());
    assert!(promo.get_auto_refresh());
    promo.invoke_run("reference".into(), 6);
    assert!(!promo.get_enough() && !promo.get_auto_refresh());
    promo.invoke_run("reference".into(), 6);
    assert!(promo.get_auto_refresh());
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "save five references", || !promo.get_busy()).await;
    assert!(promo.get_done(), "{}", promo.get_problem());
    assert_eq!((promo.get_moved(), promo.get_reference_count()), (12, 5));
    assert!(promo.get_recognition());
    capture(app, &folder.join("character-created.jpg"));
    promo.invoke_close();
    wait_for(app, "saved draft", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    let hub = app.global::<super::SeriesHub>();
    let item = hub
        .get_members()
        .iter()
        .find(|r| r.name == "푸른 하늘")
        .unwrap();
    hub.invoke_edit(item.clone());
    wait_for(app, "reopen saved references", || !promo.get_busy()).await;
    assert!(promo.get_ready(), "{}", promo.get_problem());
    assert_eq!((promo.get_count(), promo.get_reference_count()), (12, 5));
    assert_eq!(promo.get_group_name(), "주인공");
    assert!(
        !promo
            .get_tiles()
            .row_data(promo.get_cover() as usize)
            .unwrap()
            .checked
    );
    wait_for(app, "edit thumbnails", || {
        promo.get_tiles().iter().all(|t| t.photo.size().width > 0)
    })
    .await;
    capture(app, &folder.join("character-edit.jpg"));
    promo.invoke_run("suggest".into(), -1);
    assert_eq!(promo.get_reference_count(), 8);
    promo.invoke_run("toggle".into(), -1);
    promo.invoke_run("submit".into(), -1);
    wait_for(app, "update references", || !promo.get_busy()).await;
    assert!(promo.get_done(), "{}", promo.get_problem());
    assert!(!promo.get_recognition());
    promo.invoke_close();
    wait_for(app, "refresh edited references", || {
        !app.get_loading() && !app.get_series_loading()
    })
    .await;
    let updated = hub.get_members().iter().find(|r| r.id == item.id).unwrap();
    assert_eq!(
        (updated.count, updated.references, updated.enabled),
        (12, 8, false)
    );
    // Only this character has a rated image. The same name and group in the
    // first series must not leak into the restricted directory.
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute(
        "INSERT OR IGNORE INTO auto_tag_vocabulary VALUES('rating:g','rating')",
        [],
    )
    .unwrap();
    assert_eq!(
        db.execute(
            "INSERT INTO asset_auto_tags SELECT asset_id,'rating:g',1.0
        FROM character_relations WHERE target_id=?1 LIMIT 1",
            [item.id.as_str()]
        )
        .unwrap(),
        1
    );
    let visible = super::library::series_places(&root, true).unwrap();
    assert_eq!(visible.len(), 2);
    assert!(visible
        .iter()
        .all(|p| p.series_id == app.get_series_id().as_str()));
    assert!(visible.iter().any(|p| p.id == item.id.as_str()));
}

#[cfg(feature = "home-account")]
async fn tag_import_check(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    target: &str,
) {
    let source = folder.join("auto-tags.sqlite");
    let photo: String = db
        .query_row(
            "SELECT id FROM assets WHERE original_name='incoming.png'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let portrait: String = db
        .query_row(
            "SELECT id FROM assets WHERE import_source='favorite_cover'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    {
        let export = rusqlite::Connection::open(&source).unwrap();
        export.execute_batch(
            "CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES('format','lakomics-auto-tags'),('version','1'),('model','PC fixture'),('tagger_review_version','1');
             CREATE TABLE vocabulary(tag TEXT PRIMARY KEY,category TEXT NOT NULL);
             INSERT INTO vocabulary VALUES('sky','general'),('blue_sky','character');
             CREATE TABLE asset_tags(asset_id TEXT,tag TEXT,score REAL,PRIMARY KEY(asset_id,tag));
             INSERT INTO asset_tags VALUES('unknown','sky',0.91);
             CREATE TABLE tagger_vocabulary(source TEXT,tag TEXT);
             INSERT INTO tagger_vocabulary VALUES('pixai','blue_sky');
             CREATE TABLE tagger_assets(asset_id TEXT,source TEXT);
             CREATE TABLE character_scores(asset_id TEXT,source TEXT,tag TEXT,score REAL);
             CREATE TABLE target_tags(target_id TEXT,tag TEXT);"
        ).unwrap();
        export
            .execute("INSERT INTO target_tags VALUES(?1,'blue_sky')", [target])
            .unwrap();
        for asset in [&photo, &portrait] {
            export
                .execute("INSERT INTO asset_tags VALUES(?1,'blue_sky',0.95)", [asset])
                .unwrap();
            export
                .execute("INSERT INTO tagger_assets VALUES(?1,'pixai')", [asset])
                .unwrap();
            export
                .execute(
                    "INSERT INTO character_scores VALUES(?1,'pixai','blue_sky',0.95)",
                    [asset],
                )
                .unwrap();
        }
    }
    let bytes = std::fs::read(&source).unwrap();
    let ui = app.global::<super::Automation>();
    let run = |op: &str| ui.invoke_run(op.into(), Default::default());
    let count = || {
        db.query_row("SELECT count(*) FROM character_tagger_candidates WHERE target_id=?1 AND asset_id IN (?2,?3)",
        [target, &photo, &portrait], |r| r.get::<_,i32>(0)).unwrap()
    };
    ui.invoke_run("file".into(), source.to_str().unwrap().into());
    wait_for(app, "single tag export", || !ui.get_busy()).await;
    assert_eq!(ui.get_tag_model(), "PC fixture", "{}", ui.get_note());
    assert!(
        ui.get_tag_import()
            .contains("이미지 2장 · 태그 2개 · 미등록 1장 건너뜀"),
        "{}",
        ui.get_tag_import()
    );
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
    run("read");
    wait_for(app, "tag summary reload", || !ui.get_busy()).await;
    assert_eq!(ui.get_tag_model(), "PC fixture");
    run("preview");
    wait_for(app, "tag preview", || !ui.get_busy()).await;
    assert_eq!(ui.get_review_count(), 1, "{}", ui.get_note());
    assert!(ui
        .get_review_targets()
        .row_data(0)
        .unwrap()
        .contains("하늘"));
    assert_eq!(count(), 0);
    capture(app, &folder.join("tag-review.jpg"));
    // A background import can change the candidates after the preview.
    db.execute(
        "UPDATE asset_tagger_character_scores SET score=0.4 WHERE asset_id=?1",
        [&photo],
    )
    .unwrap();
    run("accept");
    wait_for(app, "changed tag preview", || !ui.get_busy()).await;
    assert!(ui.get_note().contains("다시 실행"), "{}", ui.get_note());
    assert_eq!(count(), 0);
    db.execute(
        "UPDATE asset_tagger_character_scores SET score=0.95 WHERE asset_id=?1",
        [&photo],
    )
    .unwrap();
    run("preview");
    wait_for(app, "tag preview refresh", || !ui.get_busy()).await;
    run("accept");
    wait_for(app, "tag review apply", || !ui.get_busy()).await;
    assert_eq!(count(), 1, "{}", ui.get_note());
    assert_eq!(db.query_row("SELECT asset_id FROM character_tagger_candidates WHERE target_id=?1 AND asset_id IN (?2,?3)",
        [target, &photo, &portrait], |r| r.get::<_,String>(0)).unwrap(), photo);
    capture(app, &folder.join("tag-applied.jpg"));
    println!("Tag file, summary, review, protected portraits and changed preview passed");
}

#[cfg(feature = "home-account")]
async fn artist_connections(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    author: super::Group,
) {
    let hub = app.global::<super::ArtistHub>();
    let overview = || !hub.get_saving() && !app.get_places_loading() && !app.get_loading();
    app.invoke_navigate(1);
    wait_for(app, "artist overview", || {
        overview() && app.get_overview_open()
    })
    .await;
    let other = hub.get_artists().iter().find(|r| r.name == "가을").unwrap();
    hub.invoke_submit("merge".into(), author.id.clone(), other.id);
    wait_for(app, "merge two artists", overview).await;
    assert!(hub.get_problem().is_empty(), "{}", hub.get_problem());
    let open = || {
        let row = hub
            .get_artists()
            .iter()
            .find(|r| r.id == author.id)
            .unwrap();
        hub.invoke_edit(row);
    };
    let link = |key: &str| hub.get_links().iter().position(|r| r.key == key);
    open();
    wait_for(app, "merged credits", || {
        link("artist2").is_some() && link("manual").is_some()
    })
    .await;
    assert_eq!(hub.get_links().row_count(), 3);
    capture(app, &folder.join("artist-links.jpg"));
    hub.invoke_detach(link("artist2").unwrap() as i32);
    assert_eq!(hub.get_dialog(), "detach");
    delay(60).await;
    capture(app, &folder.join("artist-detach.jpg"));
    press(app, Key::Return);
    wait_for(app, "detach member", || {
        overview() && hub.get_dialog().is_empty()
    })
    .await;
    assert!(hub
        .get_artists()
        .iter()
        .any(|row| row.name == "가을" && row.count == 1));
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM artist_merge_dismissals WHERE key_a='artist' AND key_b='artist2'",
            [],
            |r| r.get::<_, i32>(0)
        )
        .unwrap(),
        1
    );
    open();
    wait_for(app, "manual links", || link("manual").is_some()).await;
    assert!(link("artist2").is_none());
    hub.invoke_detach(link("manual").unwrap() as i32);
    delay(50).await;
    press(app, Key::Return);
    wait_for(app, "remove manual links", || {
        overview() && hub.get_dialog().is_empty()
    })
    .await;
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM asset_artist_assignments WHERE source='manual'",
            [],
            |r| r.get::<_, i32>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        db.query_row(
            "SELECT creator_handle FROM assets WHERE original_name='incoming.png'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "artist2"
    );
    assert!(hub
        .get_artists()
        .iter()
        .any(|row| row.name == "여름" && row.count == 1));
    println!("Independent account, merge dismissal, direct assignment and original credit passed");

    // Preview one URL that cannot be resolved, then an existing and a new account.
    db.execute_batch("UPDATE assets SET creator_handle=NULL, creator_name=NULL,
            source_url='https://x.com/artist/status/104' WHERE original_name='incoming.png';
        UPDATE assets SET source_url='https://x.com/i/web/status/105' WHERE original_name='32.png';").unwrap();
    app.invoke_request_places();
    wait_for(app, "URL without a handle", || {
        overview() && hub.get_fillable() == 1
    })
    .await;
    assert!(
        hub.get_source_info().contains("핸들 없음 1장"),
        "{}",
        hub.get_source_info()
    );
    let replace = |name: &str| {
        assert_eq!(
            db.execute(
                "UPDATE assets SET source_url=?1 WHERE original_name='32.png'",
                [format!("https://x.com/{name}/status/105")]
            )
            .unwrap(),
            1
        );
    };
    replace("new_artist");
    app.invoke_request_places();
    wait_for(app, "source targets", || {
        overview() && hub.get_fillable() == 2
    })
    .await;
    hub.invoke_ask("source".into());
    let target = |kind: &str| hub.get_source_rows().iter().find(|row| row.kind == kind);
    wait_for(app, "source samples", || {
        hub.get_source_rows()
            .iter()
            .filter(|row| row.covers.row_count() == 1)
            .count()
            == 2
    })
    .await;
    assert_eq!(target("known").unwrap().target, "여름");
    assert_eq!(target("new").unwrap().title, "@new_artist");
    assert!(
        hub.get_source_info().contains("기존 작가 1명")
            && hub.get_source_info().contains("새 작가 1명")
    );
    capture(app, &folder.join("source-preview.jpg"));
    replace("changed_artist");
    press(app, Key::Return);
    wait_for(app, "stale preview", || {
        !hub.get_saving() && !hub.get_problem().is_empty()
    })
    .await;
    let assignments = || {
        db.query_row(
            "SELECT count(*) FROM asset_artist_assignments WHERE source='source_url'",
            [],
            |r| r.get::<_, i32>(0),
        )
        .unwrap()
    };
    assert_eq!(assignments(), 0);
    assert!(
        hub.get_problem().contains("대상 변경"),
        "{}",
        hub.get_problem()
    );
    hub.invoke_close();
    app.invoke_request_places();
    wait_for(app, "updated preview", || {
        overview() && target("new").is_some_and(|row| row.title == "@changed_artist")
    })
    .await;
    hub.invoke_ask("source".into());
    delay(60).await;
    press(app, Key::Return);
    wait_for(app, "confirm preview", || {
        overview() && hub.get_dialog().is_empty()
    })
    .await;
    assert_eq!(assignments(), 2);
    assert_eq!(hub.get_fillable(), 0);
    open();
    wait_for(app, "source links", || link("source_url").is_some()).await;
    hub.invoke_detach(link("source_url").unwrap() as i32);
    delay(60).await;
    press(app, Key::Return);
    wait_for(app, "detach URL sources", || {
        overview() && hub.get_dialog().is_empty()
    })
    .await;
    assert_eq!(assignments(), 1);
    assert_eq!(hub.get_fillable(), 1);
    assert_eq!(
        db.query_row(
            "SELECT source_url FROM assets WHERE original_name='incoming.png'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "https://x.com/artist/status/104"
    );
    println!("Missing handle, sample covers, existing and new target, changed preview and source detachment passed");
}

#[cfg(feature = "home-account")]
async fn history_check(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    target: &str,
    x: f32,
) {
    let ui = app.global::<super::Automation>();
    if let Some(python) = std::env::var_os("LAKOMICS_CHECK_RUNTIME_PYTHON") {
        // This opt-in probe must never resolve the user's own runtime settings.
        let profile = folder.join("runtime-profile");
        assert!(folder.is_absolute());
        assert_eq!(
            std::env::var_os("APPDATA").map(PathBuf::from),
            Some(profile.clone())
        );
        let config = profile.join("com.lakomics.desktop/character-runtime.json");
        assert!(!config.exists());
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            br#"{"s36_shadow_disabled":true,"augmentation_disabled":true}"#,
        )
        .unwrap();
        let python = PathBuf::from(python);
        let models = PathBuf::from(std::env::var_os("LAKOMICS_CHECK_RUNTIME_MODELS").unwrap());
        let invalid = folder.join("empty-model-folder");
        std::fs::create_dir(&invalid).unwrap();
        for directory in [&models, &invalid] {
            let before = std::fs::read(&config).unwrap();
            ui.invoke_run(
                "setup".into(),
                serde_json::json!([python, directory]).to_string().into(),
            );
            let started = Instant::now();
            while ui.get_busy() && started.elapsed() < Duration::from_secs(62) {
                delay(60).await;
            }
            assert!(!ui.get_busy(), "runtime verification did not finish");
            let bytes = std::fs::read(&config).unwrap();
            if directory == &models {
                let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert!(
                    ui.get_configured() && ui.get_note().contains("저장 완료"),
                    "{}",
                    ui.get_note()
                );
                assert_eq!(saved["python"], serde_json::json!(python));
                assert_eq!(saved["models"], serde_json::json!(models));
                assert!(
                    saved["s36_shadow_disabled"] == true && saved["augmentation_disabled"] == true
                );
                capture(app, &folder.join("runtime-verified.jpg"));
            } else {
                assert!(ui.get_note().contains("검증 실패"), "{}", ui.get_note());
                assert_eq!(before, bytes);
            }
        }
        println!("Runtime handshake, saved switches and retention on failed setup passed");
    }
    db.execute("INSERT INTO character_reference_refreshes(target_id,series_classification_id,target_revision,
        requested_reference_set_hash,requested_reference_hashes_json,added_reference_hashes_json,
        state,eligible_count,visited_count,discovery_complete,requested_at,updated_at)
        SELECT id,series_classification_id,revision,'check','[]','[]','running',2,2,1,unixepoch(),unixepoch()
        FROM character_targets WHERE id=?1",[target]).unwrap();
    db.execute("INSERT INTO character_reference_refresh_items(target_id,request_revision,asset_id,generation,state,updated_at)
        SELECT ?1,1,id,1,'pending',unixepoch() FROM assets WHERE original_name='incoming.png'",[target]).unwrap();
    let click =
        |x, y| super::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    click(x + 282., 410.);
    delay(80).await;
    wait_for(app, "history progress", || {
        !ui.get_busy() && ui.get_history_rows().row_count() == 1
    })
    .await;
    let task = || ui.get_history_rows().row_data(0).unwrap();
    assert_eq!(task().name, "하늘");
    assert_eq!(task().done, "1 / 2장");
    assert_eq!(task().remaining, "1장");
    capture(app, &folder.join("history-progress.jpg"));
    for pause in [true, false] {
        click(x + 733., 140.);
        delay(80).await;
        wait_for(app, "history controls", || {
            !ui.get_busy() && ui.get_history_paused() == pause
        })
        .await;
        let flags=db.query_row("SELECT paused, reference_refresh_paused FROM character_autotag_control WHERE singleton=1",[],|row|Ok((row.get::<_,bool>(0)?,row.get::<_,bool>(1)?))).unwrap();
        assert_eq!(flags, (pause, pause));
        assert_eq!(task().state, if pause { "일시 정지" } else { "갱신 중" });
        if pause {
            capture(app, &folder.join("history-paused.jpg"));
        }
    }
    db.execute("UPDATE character_reference_refreshes SET state='failed',failure_count=1 WHERE target_id=?1",[target]).unwrap();
    db.execute(
        "UPDATE character_reference_refresh_items SET state='failed' WHERE target_id=?1",
        [target],
    )
    .unwrap();
    wait_for(app, "history failure poll", || {
        task().state == "실패" && task().failures == 1
    })
    .await;
    capture(app, &folder.join("history-failed.jpg"));
    println!(
        "Per-character history progress, both pause flags, resume and failed-count refresh passed"
    );
}

#[cfg(feature = "home-account")]
async fn accuracy_check(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    target: &str,
    x: f32,
) {
    // Attach scores to the two decisions made in this generated library.
    let path = folder.join("asset-edits/.cache/characters/s36_shadow.sqlite");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    assert!(!path.exists());
    let scores = rusqlite::Connection::open(path).unwrap();
    scores
        .execute_batch(
            "CREATE TABLE scores(
        asset_id TEXT NOT NULL,content_hash TEXT NOT NULL,target_id TEXT NOT NULL,
        knn3 REAL,verdict TEXT NOT NULL,policy_version TEXT NOT NULL,
        feature_id TEXT NOT NULL,native_outcome TEXT NOT NULL,native_at TEXT NOT NULL,
        scored_at TEXT NOT NULL,prior_manual_rejections INTEGER NOT NULL,
        origin TEXT NOT NULL DEFAULT 'live',PRIMARY KEY(asset_id,target_id,policy_version));
        PRAGMA user_version=1;",
        )
        .unwrap();
    for (name, verdict) in [("64.png", "automatic"), ("32.png", "recommended")] {
        let (id, hash): (String, String) = db
            .query_row(
                "SELECT id,content_hash FROM assets WHERE original_name=?1",
                [name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        scores
            .execute(
                "INSERT INTO scores VALUES(?1,?2,?3,0.1,?4,'fixture','feature','none',
            '2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',100,'live')",
                [&id, &hash, target, verdict],
            )
            .unwrap();
    }
    drop(scores);
    let ui = app.global::<super::Automation>();
    let click =
        |x, y| super::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    click(x + 150., 86.);
    delay(80).await;
    wait_for(app, "recognition tab", || !ui.get_busy()).await;
    click(x + 80., 410.);
    delay(80).await;
    wait_for(app, "series for accuracy", || {
        !ui.get_busy() && ui.get_rows().row_count() > 0
    })
    .await;
    click(x + 724., 140.);
    delay(80).await;
    wait_for(app, "judgment summary", || !ui.get_busy()).await;
    capture(app, &folder.join("accuracy.jpg"));
    let rows = ui.get_accuracy();
    assert_eq!(rows.row_count(), 3, "{}", ui.get_note());
    for (row, (count, yes, percent)) in
        rows.iter()
            .zip([("1", "1", "100%"), ("1", "0", "0%"), ("0", "0", "—")])
    {
        assert_eq!(
            (
                row.judged.as_str(),
                row.accepted.as_str(),
                row.percent.as_str()
            ),
            (count, yes, percent),
            "{}",
            row.name
        );
    }
    println!("Automatic and recommended judgments and empty review denominator passed");
}

#[cfg(all(feature = "home-account", windows))]
async fn pick_viewer(
    app: &Trial,
    folder: &std::path::Path,
    source: &str,
    id: &str,
    db: &rusqlite::Connection,
) {
    let clips = app.global::<crate::Clips>();
    wait_for(app, "gallery before pick", || {
        !app.get_loading() && app.get_current() < 0
    })
    .await;
    app.invoke_show_home(Default::default());
    wait_for(app, "home before pick", || {
        app.get_home_open() && !app.get_home_loading()
    })
    .await;
    super::desktop_check::click(app, 1230., 772., slint::platform::PointerEventButton::Left);
    wait_for(app, "open shorts", || {
        app.get_pick_mode() == 2 && !app.get_pick_loading()
    })
    .await;
    app.set_source_chosen(slint::ModelRc::new(slint::VecModel::from(vec![
        source.into()
    ])));
    app.invoke_edit_sources(false, true);
    app.invoke_pick_next(2, 60);
    wait_for(app, "catalog short", || {
        app.get_frame_number() > 0 && app.get_pick_id() == id
    })
    .await;
    clips.invoke_act("like".into(), 0);
    wait_for(app, "pick like", || !clips.get_saving()).await;
    assert!(
        clips.get_rows().row_data(0).unwrap().liked,
        "{}",
        clips.get_notice()
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM asset_likes WHERE asset_id=?1",
            [id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    clips.invoke_act("viewer".into(), 0);
    wait_for(app, "full pick viewer", || {
        clips.get_viewing() && app.get_current() == 0 && app.get_frame_number() > 0
    })
    .await;
    capture(app, &folder.join("short-viewer.jpg"));
    app.invoke_close_viewer();
    wait_for(app, "return to short", || {
        app.get_home_open() && app.get_pick_mode() == 2 && app.get_frame_number() > 0
    })
    .await;
    app.invoke_navigate_back();
    println!("Catalog short, stored like, full viewer and return passed");
}
