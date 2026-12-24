use super::{capture, delay, wait_for, Trial};
use crate::PcTools;
use slint::{ComponentHandle, Model};
use std::{fs, path::Path, rc::Rc};

pub(super) async fn check(app: &Trial, folder: &Path, case: &str) {
    let root = folder.join("library");
    fs::create_dir(&root).unwrap();
    let library = app_lib::library::Library::open(&root).unwrap();
    let db = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL;SELECT count(*) FROM assets;")
        .unwrap();
    if matches!(case, "uploads" | "upkeep" | "gif") {
        use app_lib::library::models::{IngestMediaRequest, ImportSource};
        let file = folder.join(if case == "gif" {
            "fixture.gif"
        } else {
            "fixture.png"
        });
        if case == "gif" {
            save_gif(&file);
        } else {
            image::RgbImage::new(20, 30).save(&file).unwrap();
        }
        library
            .ingest_media(IngestMediaRequest {
                source_path: file,
                classification_id: None,
                source_url: None,
                collected_at: Some("2026-10-04T00:00:00Z".into()),
                replace_duplicate_metadata: false,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::Direct,
                import_batch_id: "00000000-0000-4000-8000-00000000abce".into(),
            })
            .unwrap();
        db.execute_batch("UPDATE library_settings SET cloud_sync_enabled=1,cloud_api_base_url='https://fixture.invalid';
                        DELETE FROM cloud_sync_queue WHERE entity_type='asset'").unwrap();
        // A generated library without a running supervisor. No transport observes the queue.
        app.set_server_ready(true);
    }
    drop(library);
    app.set_library(true);
    app.set_allow_asset_edit(true);
    app.set_library_location(root.to_string_lossy().as_ref().into());
    let connected = (case == "uploads").then(|| {
        let owner = std::sync::Arc::new(crate::home_notes::Editor::for_assets(&root).unwrap());
        let settings = folder.join("library-machine.json");
        fs::write(&settings, b"{}").unwrap();
        owner.inner.pc_use_machine_settings(settings);
        owner
    });
    crate::pc_tools::attach(app, root.clone(), Rc::new(move || connected.clone()));
    if case == "archive" {
        return archive(app, folder, &root).await;
    }
    if case == "picks" {
        return picks(app, folder, &root).await;
    }
    if case == "gif" {
        return gif(app, folder, &root).await;
    }
    app.invoke_visit(5, "settings".into(), Default::default());
    delay(90).await;
    match case {
        "system" => system(app, folder).await,
        "issues" => issues(app, folder, &db).await,
        "jobs" => jobs(app, folder, &db).await,
        "upkeep" => upkeep(app, folder, &db).await,
        "uploads" => uploads(app, folder, &db).await,
        "pet" => pet(app, folder).await,
        "exchange" => exchange(app, folder).await,
        "exchange-settings" => exchange_settings(app, folder).await,
        "activity" => activity(app, folder, &db).await,
        "metadata" => metadata(app, folder, &db).await,
        "library" => switch(app, folder).await,
        "backups" => backups(app, folder, db).await,
        _ => panic!("Unexpected PC settings check"),
    }
}

async fn metadata(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let source = folder.join("메타데이터");
    fs::create_dir(&source).unwrap();
    image::RgbImage::from_fn(60, 40, |x, y| image::Rgb([x as u8 * 3, y as u8 * 4, 145]))
        .save(source.join("a.png"))
        .unwrap();
    let url = "https://x.com/fixture/status/7";
    let doc = serde_json::json!({
       "format":"lakomics-x-metadata","version":3,
       "tagLayout":{"primarySlots":[{"name":"풍경","secondarySlots":[{"name":"노을"}]}]},
       "items":(["a.png","missing.png"].map(|name|serde_json::json!({"filename":name,"tagPath":"풍경 > 노을","tweetUrl":url,"savedAt":"2026-10-07T11:30:00Z"})))
    });
    fs::write(source.join("lakomics-x-metadata.json"), doc.to_string()).unwrap();
    let ui = app.global::<PcTools>();
    ui.set_recent_folder(source.to_string_lossy().as_ref().into());
    ui.invoke_open("metadata".into());
    for i in 0..2 {
        ui.invoke_act("recent".into());
        wait_for(app, "metadata preview", || !ui.get_busy()).await;
        assert!(
            ui.get_rows().iter().any(|r| r.label == "missing.png"),
            "{}",
            ui.get_status()
        );
        ui.invoke_act("ask".into());
        assert!(!ui.get_pending().is_empty(),"{}",ui.get_status());
        ui.invoke_submit();
        wait_for(app, "metadata import", || !ui.get_busy()).await;
        assert!(
            ui.get_status()
                .contains(if i == 0 { "추가 1개" } else { "중복 1개" }),
            "{}",
            ui.get_status()
        );
        if i == 0 {
            delay(100).await;
            capture(app, &folder.join("metadata.jpg"));
        }
    }
    let count:i64=db.query_row("SELECT count(*) FROM assets a JOIN asset_classifications c ON c.asset_id=a.id JOIN classification_entries t ON t.id=c.classification_id JOIN classification_entries p ON t.parent_id=p.id WHERE p.name='풍경' AND t.name='노을' AND a.source_url=? AND a.collected_at LIKE '2026-10-07%' AND a.import_source='metadata_import'",[url],|row|row.get(0)).unwrap();
    assert_eq!(count, 1);
    println!(
        "Metadata scan, skipped file, folder reuse, timestamp, source and exact duplicate passed"
    );
}

async fn switch(app: &Trial, folder: &Path) {
    use crate::pc_tools::switch::{arguments, prepare};
    let other = folder.join("다른 폴더");
    fs::create_dir(&other).unwrap();
    prepare(&other, true, true).unwrap();
    prepare(&other, false, false).unwrap();
    let args = [
        "--video-decoder",
        "nvdec-copy",
        "--library",
        "old",
        "--edit-assets",
        "--sync-server",
    ]
    .map(std::ffi::OsString::from);
    let changed = arguments(args.to_vec(), &other).unwrap();
    assert_eq!(changed[3], other.as_os_str());
    assert_eq!(args[4..], changed[4..]);
    assert_eq!(args[..3], changed[..3]);
    let ui = app.global::<PcTools>();
    ui.invoke_open("library".into());
    assert!(ui.get_rows().row_count() > 0);
    delay(75).await;
    capture(app, &folder.join("library.jpg"));
    println!("New library, read-only reopen and launch options passed");
}

async fn backups(app: &Trial, folder: &Path, db: rusqlite::Connection) {
    let root = folder.join("library");
    let ui = app.global::<PcTools>();
    ui.invoke_open("backups".into());
    wait_for(app, "backup list", || !ui.get_busy()).await;
    assert!(
        ui.get_rows().iter().any(|row| row.action == "local-save"),
        "{}",
        ui.get_status()
    );
    ui.invoke_act("local-save".into());
    wait_for(app, "local snapshot", || !ui.get_busy()).await;
    assert!(
        ui.get_rows()
            .iter()
            .any(|row| row.action == "file:0" && !row.disabled),
        "{}",
        ui.get_status()
    );
    ui.invoke_act("file:0".into());
    assert_eq!(ui.get_pending(), "restore:0");
    delay(85).await;
    capture(app, &folder.join("recovery.jpg"));
    ui.invoke_back();
    let writer = crate::home_notes::Editor::for_assets(&root).unwrap();
    let data = writer.inner.pc_backups(false).unwrap();
    let request =
        serde_json::json!({"library":data["library"],"kind":"local","file":data["files"][0]});
    drop(writer);
    db.execute_batch("CREATE TABLE after_snapshot(id INTEGER)")
        .unwrap();
    drop(db);
    // No reader or live UI services may be holding the database during recovery.
    let result = app_lib::library::MemoEditor::pc_recover(&root, &request).unwrap();
    let conn = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE name='after_snapshot'",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert!(
        fs::read_dir(root.join("backups"))
            .unwrap()
            .flatten()
            .count()
            >= 2
    );
    println!("Local snapshot, selected restore and pre-restore safety copy passed: {result}");
}

async fn system(app: &Trial, folder: &Path) {
    use app_lib::pc_workload as mode;
    use crate::pc_tools::system;
    let path = folder.join("config/library-machine.json");
    crate::library::comics::MACHINE_FILE
        .set(Some(path.clone()))
        .unwrap();
    let _system = system::start(app);
    let ui = app.global::<PcTools>();
    ui.invoke_open("system".into());
    ui.invoke_act("machine".into());
    ui.invoke_act("auto".into());
    ui.set_value("12".into());
    ui.invoke_act("minutes".into());
    ui.invoke_act("light".into());
    let state = mode::status();
    assert!(
        state.selected
            && !state.main
            && state.light
            && state.restricted
            && state.minutes == Some(12)
    );
    assert!(state.available && state.tray && path.is_file());
    delay(160).await;
    capture(app, &folder.join("system.jpg"));
    ui.invoke_act("light".into());
    assert!(!mode::status().light && mode::restricted());
    assert!(system::hide_on_close(app) && mode::status().hidden);
    delay(280).await;
    system::restore(app);
    assert!(!mode::status().hidden);
    ui.invoke_act("tray".into());
    assert!(!system::hide_on_close(app));
    println!("Machine profile, saving, recovery, Windows tray hide and restore passed");
}

async fn archive(app: &Trial, folder: &Path, root: &Path) {
    use app_lib::archive as api;
    let dir = folder.join("서고");
    let nested = dir.join("풍경").join("바다");
    fs::create_dir_all(&nested).unwrap();
    image::RgbImage::from_pixel(128, 96, image::Rgb([60, 115, 133]))
        .save(dir.join("풍경/하늘.png"))
        .unwrap();
    fs::copy(
        std::env::current_exe()
            .unwrap()
            .with_file_name("gallery-clip.mp4"),
        nested.join("물결.mp4"),
    )
    .unwrap();
    for (i, (w, h)) in [(132, 96), (82, 128), (108, 112), (154, 76), (102, 98)]
        .into_iter()
        .enumerate()
    {
        image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x + 40) as u8, (y + 65) as u8, 100 + 26 * i as u8])
        })
        .save(dir.join(format!("빛 {i}.png")))
        .unwrap();
    }
    let mut db = api::open_archive_db(root).unwrap();
    let source = api::add_root(&db, &dir, Some("색과 풍경")).unwrap();
    api::scan_root(&mut db, &source.id).unwrap();
    let extra = folder.join("전시");
    fs::create_dir(&extra).unwrap();
    for i in 0..5 {
        fs::copy(
            dir.join(format!("빛 {i}.png")),
            extra.join(format!("색 {i}.png")),
        )
        .unwrap();
    }
    let second = api::add_root(&db, &extra, Some("전시")).unwrap();
    api::scan_root(&mut db, &second.id).unwrap();
    let sample: String = db
        .query_row(
            "SELECT id FROM archive_items WHERE root_id=?1 LIMIT 1",
            [&second.id],
            |row| row.get(0),
        )
        .unwrap();
    api::set_items_tags(&db, &[sample], &["전시".into(), "색상".into()], &[]).unwrap();
    drop(db);
    crate::archive::attach(app, root.into(), Rc::new(|| None));
    app.invoke_show_archive();
    let ui = app.global::<crate::Archive>();
    wait_for(app, "archive overview", || {
        ui.get_overview()
            && ui.get_folder_count() == 2
            && ui.get_total() == 12
            && ui.get_tiles().iter().take(2).all(|r| {
                r.connected
                    && r.cover.size().width > 0
                    && r.strip.row_count() == 4
                    && r.strip.iter().all(|image| image.size().width > 0)
            })
            && ui
                .get_tiles()
                .iter()
                .skip(2)
                .all(|r| r.video || r.cover.size().width > 0)
    })
    .await;
    let first = ui
        .get_tiles()
        .iter()
        .position(|r| r.name == "색과 풍경")
        .unwrap();
    assert_eq!(ui.get_top_tags().row_count(), 2);
    capture(app, &folder.join("archive-overview.jpg"));
    ui.invoke_request("folder".into(), first as i32, Default::default());
    wait_for(app, "archive folder", || {
        !ui.get_busy() && ui.get_tiles().row_count() == 6
    })
    .await;
    let tile = ui.get_tiles().row_data(0).unwrap();
    assert!(tile.folder && tile.meta.contains("이미지 1") && tile.meta.contains("영상 1"));
    wait_for(app, "archive previews", || {
        ui.get_tiles()
            .iter()
            .all(|tile| tile.cover.size().width > 0)
    })
    .await;
    capture(app, &folder.join("archive.jpg"));
    ui.invoke_view(1);
    wait_for(app, "archive viewer", || ui.get_original().size().width > 0).await;
    capture(app, &folder.join("archive-viewer.jpg"));
    ui.invoke_view(-1);
    ui.invoke_request("recursive".into(), -1, Default::default());
    wait_for(app, "archive descendants", || {
        !ui.get_busy() && ui.get_total() == 7
    })
    .await;
    ui.invoke_request("media".into(), 2, Default::default());
    wait_for(app, "archive videos", || {
        !ui.get_busy() && ui.get_total() == 1
    })
    .await;
    assert!(ui.get_tiles().row_data(0).unwrap().video);
}

async fn picks(app: &Trial, folder: &Path, root: &Path) {
    use app_lib::archive as api;
    let dir = folder.join("외부 영상");
    fs::create_dir(&dir).unwrap();
    fs::copy(
        std::env::current_exe()
            .unwrap()
            .with_file_name("gallery-clip.mp4"),
        dir.join("바다.mp4"),
    )
    .unwrap();
    let mut db = api::open_archive_db(root).unwrap();
    let source = api::add_root(&db, &dir, Some("외부 영상")).unwrap();
    api::scan_root(&mut db, &source.id).unwrap();
    assert_eq!(
        db.execute("UPDATE archive_items SET duration_ms=65000", [])
            .unwrap(),
        1
    );
    let path = folder.join("picks.json");
    app.set_pick_settings(path.to_string_lossy().as_ref().into());
    app.set_safe_only(false);
    app.invoke_show_home(Default::default());
    wait_for(app, "home recommendations", || {
        app.get_home_open() && !app.get_home_loading()
    })
    .await;
    crate::home_picks::attach(app, Some(root.into()));
    let clips = app.global::<crate::Clips>();
    app.invoke_pick(1);
    wait_for(app, "archive recommendations", || !app.get_pick_loading()).await;
    assert!(
        clips
            .get_rows()
            .row_data(0)
            .is_some_and(|r| r.id.starts_with("archive:")),
        "{}",
        app.get_pick_title()
    );
    app.invoke_open_sources();
    wait_for(app, "archive sources", || !app.get_source_loading()).await;
    assert!(app
        .get_source_chosen()
        .iter()
        .any(|id| id.as_str() == format!("archive:{}", source.id)));
    app.set_source_kind(2);
    delay(80).await;
    capture(app, &folder.join("sources.jpg"));
    app.invoke_finish_sources(true);
    wait_for(app, "filtered recommendations", || !app.get_pick_loading()).await;
    clips.invoke_act("like".into(), 0);
    wait_for(app, "archive favorite", || !clips.get_saving()).await;
    assert!(db
        .query_row("SELECT favorite FROM archive_items", [], |r| r
            .get::<_, bool>(0))
        .unwrap());
    clips.invoke_act("exclude".into(), 0);
    wait_for(app, "exclude archive item", || !app.get_pick_loading()).await;
    assert_eq!(clips.get_rows().row_count(), 0);
    crate::home_picks::attach(app, Some(root.into()));
    app.invoke_pick(1);
    wait_for(app, "persistent exclusion", || !app.get_pick_loading()).await;
    assert_eq!(clips.get_removed(), 1);
    assert_eq!(clips.get_rows().row_count(), 0);
    clips.invoke_act("reset".into(), 0);
    wait_for(app, "reset recommendation exclusions", || {
        !app.get_pick_loading()
    })
    .await;
    assert_eq!(clips.get_rows().row_count(), 1);
    assert_eq!(clips.get_removed(), 0);
    let prefs: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert!(prefs["long"] == 2 && prefs["short"] == 0 && prefs["videos"] == serde_json::json!([]));
    println!("Archive root, mode filter, favorite, persistent exclusion and reset passed");
}

async fn issues(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    db.execute_batch("INSERT INTO authority_intent_drops VALUES('albums',1,'revisionConflict','one','2026-10-01T00:00:00Z')").unwrap();
    let ui = app.global::<PcTools>();
    ui.invoke_open("issues".into());
    wait_for(app, "read sync issues", || !ui.get_busy()).await;
    assert!(
        ui.get_rows().iter().any(|r| r.detail.contains("다른 기기")),
        "{}",
        ui.get_status()
    );
    delay(100).await;
    capture(app, &folder.join("issues.jpg"));
    ui.invoke_act("ack".into());
    wait_for(app, "acknowledge cancellation", || !ui.get_busy()).await;
    assert_eq!(
        db.query_row(
            "SELECT dropped_count FROM authority_intent_drops WHERE domain='albums'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert!(!ui.get_rows().iter().any(|r| r.action == "ack"));
    println!("Sync conflict detail and local acknowledgment passed");
}

const GIF_COLORS: [[u8; 4]; 3] = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]];

fn save_gif(path: &Path) {
    use image::{codecs::gif::GifEncoder, Delay, Frame, RgbaImage};
    let mut gif = GifEncoder::new(fs::File::create(path).unwrap());
    for color in GIF_COLORS {
        let picture = RgbaImage::from_pixel(320, 240, image::Rgba(color));
        let delay = Delay::from_numer_denom_ms(120, 1);
        gif.encode_frame(Frame::from_parts(picture, 0, 0, delay))
            .unwrap();
    }
}

/// A GIF is listed with the images, plays in the viewer and stops on close.
async fn gif(app: &Trial, folder: &Path, root: &Path) {
    app.invoke_navigate(0);
    for filter in [0, 1] {
        app.set_media_filter(filter);
        if filter == 0 {
            crate::gallery::library(app, root.to_owned());
        } else {
            app.invoke_browse(Default::default(), false, false, 0);
        }
        wait_for(app, "GIF thumbnail", || {
            !app.get_loading()
                && app.get_total() == 1
                && app
                    .get_previews()
                    .row_data(0)
                    .is_some_and(|p| p.size().width > 0)
        })
        .await;
    }
    app.invoke_open_at(0);
    let mut seen = [false; 3];
    for _ in 0..150 {
        if let Some(pixels) = app.get_original().to_rgba8() {
            let first = pixels.as_slice()[0];
            if app.get_loaded() == 0 {
                for (i, c) in GIF_COLORS.iter().enumerate() {
                    seen[i] |= [first.r, first.g, first.b, first.a] == *c;
                }
            }
        }
        delay(16).await;
    }
    assert_eq!(seen, [true; 3], "GIF frames did not change");
    app.invoke_close_viewer();
    delay(400).await;
    assert_eq!(app.get_original().size().width, 0);
    app.invoke_visit(5, "settings".into(), Default::default());
    delay(90).await;
    for _ in 0..6 {
        crate::scenario::press(app, slint::platform::Key::DownArrow);
    }
    delay(250).await;
    capture(app, &folder.join("about.jpg"));
    println!("GIF listing, playback and stop passed");
}

/// The daily backup and Trash retention start without opening a job page.
async fn upkeep(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let root = folder.join("library");
    let backups = || {
        fs::read_dir(root.join("backups"))
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().ends_with(".sqlite"))
            .count()
    };
    crate::library::comics::MACHINE_FILE
        .set(Some(folder.join("config/library-machine.json")))
        .unwrap();
    let old = (chrono::Utc::now() - chrono::Duration::days(31)).to_rfc3339();
    db.execute("UPDATE library_settings SET cloud_sync_enabled=0", [])
        .unwrap();
    let kept: i64 = db
        .query_row(
            "SELECT trash_retention_days FROM library_settings",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 30);
    db.execute("UPDATE assets SET status='trash',trashed_at=?1", [&old])
        .unwrap();
    assert_eq!(backups(), 0);
    app.set_auto_assets(true);
    let start = std::time::Instant::now();
    let left = || {
        db.query_row("SELECT count(*) FROM assets", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    while backups() == 0 || left() > 0 {
        assert!(
            start.elapsed().as_secs() < 80,
            "backups {} trash {}",
            backups(),
            left()
        );
        delay(250).await;
    }
    println!(
        "Automatic backup and expired Trash removal passed after {} s",
        start.elapsed().as_secs()
    );
}

async fn jobs(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let ui = app.global::<PcTools>();
    let settings = folder.join("config/library-machine.json");
    crate::library::comics::MACHINE_FILE
        .set(Some(settings))
        .unwrap();
    ui.invoke_open("jobs".into());
    wait_for(app, "15 automatic jobs", || ui.get_rows().row_count() == 15).await;
    ui.invoke_act("run:backup".into());
    assert_eq!(ui.get_active_jobs(), 1);
    ui.invoke_act("run:backup".into());
    assert_eq!(ui.get_active_jobs(), 1);
    wait_for(app, "backup execution", || ui.get_active_jobs() == 0).await;
    assert!(ui.get_status().contains("백업 완료"), "{}", ui.get_status());
    ui.invoke_act("run:databaseOptimize".into());
    assert!(ui.get_pending().is_empty());
    assert_eq!(ui.get_active_jobs(), 1);
    wait_for(app, "exclusive database optimization", || {
        ui.get_active_jobs() == 0
    })
    .await;
    assert!(
        ui.get_status().contains("최적화 완료"),
        "{}",
        ui.get_status()
    );
    let integrity: String = db
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    ui.invoke_act("detail:backup".into());
    wait_for(app, "backup history", || {
        ui.get_rows()
            .iter()
            .any(|r| r.label == "마지막 결과" && r.detail.contains("MiB"))
    })
    .await;
    ui.invoke_act("list".into());
    delay(140).await;
    capture(app, &folder.join("jobs.jpg"));
    assert!(ui
        .get_rows()
        .iter()
        .any(|r| r.action == "run:launchbox" && r.disabled));
    assert!(ui
        .get_rows()
        .iter()
        .any(|r| r.action == "run:cardCutouts" && r.disabled));
    ui.invoke_act("run:mangaSpines".into());
    wait_for(app, "empty spine queue", || ui.get_active_jobs() == 0).await;
    assert!(ui.get_status().contains("0개 처리"), "{}", ui.get_status());
    println!(
        "15 jobs, duplicate prevention, shared backup history and exclusive optimization passed"
    );
}

async fn uploads(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let ui = app.global::<PcTools>();
    let queued = || {
        db.query_row(
            "SELECT COUNT(*) FROM cloud_sync_queue WHERE entity_type='asset' AND status='pending'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
    };
    ui.invoke_open("uploads".into());
    wait_for(app, "upload status", || !ui.get_busy()).await;
    ui.invoke_act("check".into());
    wait_for(app, "read-only preflight", || !ui.get_busy()).await;
    assert_eq!(queued(), 0);
    assert!(
        ui.get_rows()
            .iter()
            .any(|r| r.action == "prepare" && !r.disabled),
        "{} {:?}",
        ui.get_status(),
        ui.get_rows()
            .iter()
            .map(|r| (r.label, r.detail))
            .collect::<Vec<_>>()
    );
    ui.invoke_act("prepare".into());
    assert_eq!(ui.get_pending(), "start");
    ui.invoke_back();
    assert_eq!(queued(), 0);
    delay(90).await;
    capture(app, &folder.join("uploads.jpg"));
    ui.invoke_act("prepare".into());
    ui.invoke_submit();
    wait_for(app, "seed fixture only", || !ui.get_busy()).await;
    assert_eq!(queued(), 1, "{}", ui.get_status());
    ui.invoke_act("pause".into());
    wait_for(app, "pause", || !ui.get_busy()).await;
    db.execute(
        "UPDATE cloud_sync_queue SET status='uploading' WHERE entity_type='asset'",
        [],
    )
    .unwrap();
    ui.invoke_act("reconcile".into());
    ui.invoke_submit();
    wait_for(app, "recover interrupted", || !ui.get_busy()).await;
    assert_eq!(queued(), 1);
    db.execute(
        "UPDATE cloud_sync_queue SET status='failed' WHERE entity_type='asset'",
        [],
    )
    .unwrap();
    ui.invoke_act("load".into());
    wait_for(app, "read failure", || !ui.get_busy()).await;
    assert!(ui.get_rows().iter().any(|r| r.action == "retry"));
    ui.invoke_act("retry".into());
    wait_for(app, "retry failure while paused", || !ui.get_busy()).await;
    assert_eq!(queued(), 1);
    assert!(ui.get_rows().iter().any(|r| r.action == "resume"));
    ui.invoke_act("resume".into());
    wait_for(app, "resume", || !ui.get_busy()).await;
    let control: String = db
        .query_row("SELECT state FROM cloud_backfill_control", [], |r| r.get(0))
        .unwrap();
    assert_eq!(control, "running");
    println!(
        "Fixture preflight, cancel, queue, pause, recover, retry, resume passed without transport"
    );
}

async fn activity(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    use app_lib::pc_activity::Job;
    let ui = app.global::<PcTools>();
    let mut task = Job::start(
        "fixture-character",
        "character_history",
        "캐릭터 분석",
        Some("character"),
    );
    task.progress(1, Some(4), None);
    let mut failed = Job::start("pc-job:backup", "pc_job", "관리 정보 백업", None);
    failed.complete(&Err::<(), _>("백업 실패"));
    Job::start("fixture-wait", "fixture", "파일 가져오기", None).defer(None);
    let mut done = Job::start(
        "fixture-done",
        "metadata_import",
        "메타데이터 폴더 가져오기",
        None,
    );
    done.complete(&Ok::<(), &str>(()));
    ui.invoke_open("activity".into());
    let op = |p: &str| {
        ui.get_rows()
            .iter()
            .find(|r| r.action.starts_with(p))
            .unwrap()
            .action
    };
    let paused = || {
        db.query_row(
            "SELECT paused FROM character_autotag_control WHERE singleton=1",
            [],
            |r| r.get::<_, bool>(0),
        )
        .unwrap()
    };
    ui.invoke_act(op("pause:"));
    wait_for(app, "pause", || !ui.get_busy()).await;
    assert!(paused(), "{}", ui.get_status());
    assert!(ui.get_rows().iter().any(|r| r.label.contains("1/4")));
    delay(120).await;
    capture(app, &folder.join("center.jpg"));
    ui.invoke_act(op("resume:"));
    wait_for(app, "resume", || !ui.get_busy()).await;
    assert!(!paused(), "{}", ui.get_status());
    task.complete(&Ok::<(), &str>(()));
    let close = ui
        .get_rows()
        .iter()
        .find(|r| r.label.contains("메타데이터"))
        .unwrap()
        .alternate;
    ui.invoke_act(close);
    assert!(!ui.get_rows().iter().any(|r| r.label.contains("메타데이터")));
    ui.invoke_act(op("retry:"));
    wait_for(app, "retry manual backup", || {
        ui.get_page() == "jobs" && ui.get_status().contains("백업 완료")
    })
    .await;
    println!("Activity pause, resume, dismiss and retry passed");
}

async fn exchange_settings(app: &Trial, folder: &Path) {
    use app_lib::pc_exchange::{self as api, DirectReceive};
    let ui = app.global::<PcTools>();
    assert_eq!(api::revision(), 0);
    ui.invoke_open("exchange-settings".into());
    assert!(ui.get_status().contains("서버 동기화"));
    app.set_server_ready(true);
    crate::pc_tools::exchange::show_settings(
        app,
        api::Settings {
            configured: true,
            state: "ready",
            message: None,
            direct: DirectReceive::Blocked,
        },
        "",
    );
    assert!(ui.get_masked());
    ui.set_value("example".into());
    assert!(ui.get_rows().iter().any(|r| r.action == "allow" && !r.disabled));
    for op in ["save", "remove"] {
        ui.invoke_act(op.into());
        assert_eq!(ui.get_pending().as_str(), format!("confirm-{op}"));
        ui.invoke_back();
    }
    ui.set_value(Default::default());
    delay(90).await;
    capture(app, &folder.join("exchange-settings.jpg"));
    ui.set_value("fixture".into());
    ui.invoke_close();
    assert!(ui.get_value().is_empty());
    assert_eq!(api::revision(), 0);
    println!("Key prompts cancelled and network action available without invoking Windows approval");
}

async fn exchange(app: &Trial, folder: &Path) {
    use app_lib::pc_exchange::{
        Availability, DeviceView, Snapshot, OutgoingRow, IncomingRow, ReceivedRow, revision,
    };
    use slint::winit_030::winit::event::WindowEvent;
    let ui = app.global::<PcTools>();
    app.invoke_show_exchange();
    assert_eq!(ui.get_page(), "exchange");
    assert_eq!(revision(), 0);
    app.set_server_ready(true);
    let at = Some("2026-12-20T02:00:00Z".to_owned());
    let peer = Some("tablet".to_owned());
    let device = Some("태블릿".to_owned());
    let mut view = Snapshot {
        self_name: Some("이 PC".into()),
        availability: Availability {
            state: "ready",
            message: None,
            needs_token: false,
        },
        devices: vec![
            DeviceView {
                device_id: "tablet".into(),
                name: "태블릿".into(),
                kind: "tablet".into(),
            },
            DeviceView {
                device_id: "phone".into(),
                name: "휴대폰".into(),
                kind: "phone".into(),
            },
        ],
        received: vec![ReceivedRow {
            transfer_id: "landed".into(),
            batch_id: None,
            from_device: peer.clone(),
            from_name: device.clone(),
            file_name: "풍경.jpg".into(),
            size_bytes: 234114,
            received_at: at.clone().unwrap(),
            exists: true,
            route: Some("lan"),
        }],
        incoming: vec![IncomingRow {
            transfer_id: "receive".into(),
            batch_id: None,
            from_device: peer.clone(),
            from_name: device.clone(),
            created_at: at.clone(),
            file_name: "그림 모음.zip".into(),
            size_bytes: 536870912,
            done: 134217728,
            state: "downloading",
            message: None,
        }],
        outgoing: vec![OutgoingRow {
            transfer_id: "send".into(),
            batch_id: None,
            to_device: peer,
            to_name: device,
            created_at: at,
            file_name: "사진.png".into(),
            size_bytes: 463444,
            done: 0,
            state: "failed",
            message: Some("네트워크 연결 끊김".into()),
            note: None,
            retryable: true,
            cancellable: true,
            route: None,
        }],
        token_configured: true,
        unseen: 0,
        folder: Some("다운로드 / Lakomics".into()),
    };
    let mut other = view.outgoing[0].clone();
    other.transfer_id = "other".into();
    other.file_name = "제외.jpg".into();
    other.to_device = Some("phone".into());
    view.outgoing.push(other);
    let render = crate::pc_tools::exchange::render;
    render(app, view.clone(), "");
    let rows = || ui.get_rows().iter().collect::<Vec<_>>();
    assert!(!rows().iter().any(|r| r.label.contains("제외.jpg")));
    assert!(rows().iter().any(|r| r.detail.contains("25%")));
    assert!(rows()
        .iter()
        .any(|r| r.action == "open:landed" && r.alternate == "reveal:landed"));
    assert!(rows()
        .iter()
        .any(|r| r.action == "retry:send" && r.alternate == "clear:send"));
    delay(100).await;
    capture(app, &folder.join("exchange.jpg"));
    for op in ["open:landed", "clear:send"] {
        ui.invoke_act(op.into());
        assert_eq!(ui.get_pending().as_str(), format!("confirm:{op}"));
        ui.invoke_back();
    }
    let file = folder.join("메모.txt");
    let sub = folder.join("앨범");
    fs::write(&file, b"test").unwrap();
    fs::create_dir(&sub).unwrap();
    for p in [&file, &sub] {
        let _ = crate::drop_preview::event(app, &WindowEvent::DroppedFile(p.clone()));
    }
    assert_eq!(ui.get_pending(), "send");
    assert!(ui.get_peer_name().contains("태블릿") && ui.get_question().contains("2개"));
    assert!(ui.get_question().contains("메모.txt") && ui.get_question().contains("앨범"));
    delay(100).await;
    capture(app, &folder.join("send.jpg"));
    ui.invoke_back();
    assert!(file.is_file() && sub.is_dir());
    ui.set_inbox_only(true);
    render(app, view.clone(), "");
    assert!(!rows().iter().any(|r| r.action == "retry:send"));
    ui.set_inbox_only(false);
    ui.set_peer("phone".into());
    render(app, view, "");
    assert!(rows().iter().any(|r| r.label.contains("제외.jpg")));
    assert!(!rows().iter().any(|r| r.action == "open:landed"));
    assert_eq!(revision(), 0);
    println!(
        "Multi-file drop and cancel, target filtering, progress and receipt actions passed offline"
    );
}

async fn pet(app: &Trial, folder: &Path) {
    use app_lib::pc_activity::Job;
    use slint::winit_030::winit::event::WindowEvent;
    let ui = app.global::<PcTools>();
    let path = folder.join("config/library-machine.json");
    crate::library::comics::MACHINE_FILE
        .set(Some(path.clone()))
        .unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let ctrl = crate::pc_tools::system::pet().unwrap();
    app.set_motion_choice(1);
    ui.invoke_open("pet".into());
    wait_for(app, "read pet settings", || !ui.get_busy()).await;
    assert!(ui.get_pet_ready(), "{}", ui.get_status());
    assert!(!ctrl.live());
    if let Some(zip) = std::env::var_os("LAKOMICS_CHECK_PET_ZIP") {
        let _ = crate::drop_preview::event(app, &WindowEvent::DroppedFile(zip.into()));
        wait_for(app, "import pet", || !ui.get_busy()).await;
        assert!(
            ui.get_rows().iter().any(|r| r.action.starts_with("select:")
                && r.action != "select:kim-pine"
                && r.disabled),
            "{}",
            ui.get_status()
        );
    }
    ui.invoke_act("faster".into());
    wait_for(app, "playback speed", || !ui.get_busy()).await;
    ui.invoke_act("repeat".into());
    wait_for(app, "play once", || !ui.get_busy()).await;
    assert!(ui.get_pet_caption().contains("125%"));
    wait_for(app, "last pose", || ui.get_pet_frame() == 5).await;
    ui.invoke_act("replay".into());
    wait_for(app, "preview replay", || ui.get_pet_frame() < 2).await;
    ui.invoke_act("toggle".into());
    wait_for(app, "show pet", || !ui.get_busy()).await;
    assert!(ctrl.live(), "{}", ui.get_status());
    delay(320).await;
    let initial = ctrl.size().unwrap();
    ui.invoke_act("smaller".into());
    wait_for(app, "resize overlay", || {
        !ui.get_busy()
            && ctrl
                .size()
                .is_some_and(|sz| sz.width > 0 && sz.width < initial.width)
    })
    .await;
    ui.invoke_act("reset".into());
    delay(430).await;
    assert!(path.with_file_name("desktop-pet-position.json").exists());
    let mut job = Job::start("test-work", "pc_job", "로컬 백업", None);
    delay(400).await;
    assert_eq!(
        ctrl.motion(),
        Some(0),
        "Short work should not interrupt the pet"
    );
    wait_for(app, "pet working", || ctrl.motion() == Some(7)).await;
    ui.invoke_act("next".into());
    assert_eq!(ui.get_pet_row(), 8);
    assert_eq!(ctrl.motion(), Some(7));
    delay(100).await;
    capture(app, &folder.join("pet.jpg"));
    job.complete(&Ok::<(), &str>(()));
    wait_for(app, "pet completion", || ctrl.motion() == Some(8)).await;
    ui.invoke_act("follow".into());
    wait_for(app, "unlink activity", || {
        !ui.get_busy() && ctrl.motion() == Some(0)
    })
    .await;
    ui.invoke_act("toggle".into());
    wait_for(app, "hide pet", || !ui.get_busy()).await;
    assert!(!ctrl.live());
    let persisted: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let pet = &persisted["desktopPet"];
    assert_eq!(pet["size"], 144);
    assert_eq!(pet["motions"]["7"]["speed"], 125);
    assert_eq!(pet["motions"]["7"]["repeat"], false);
    assert_eq!(pet["enabled"], false);
    println!("Pet overlay, position, per-motion settings and task feedback passed");
}
