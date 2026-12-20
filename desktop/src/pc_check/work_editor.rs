use super::*;

pub(super) async fn work_editor_check(app: &Trial, folder: &std::path::Path) {
    let ui = app.global::<crate::WorkEdit>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    let edit = |key: &str, value: &str| {
        let (i, mut f) = ui
            .get_items()
            .iter()
            .enumerate()
            .find(|(_, f)| f.key == key)
            .unwrap();
        f.value = value.into();
        ui.get_items().set_row_data(i, f);
    };
    for (kind, key) in [("game", "find:igdb"), ("movie", "find:tmdb")] {
        act("new", kind);
        act("pick", key);
        assert_eq!(ui.get_page(), "search");
        act("back", "");
        assert_eq!(ui.get_page(), "new");
        act("close", "");
    }
    act("new", "game");
    act("manual", "");
    ui.set_draft_name("별을 따라서".into());
    act("submit", "");
    wait_for(app, "game created", || !ui.get_busy()).await;
    edit("platforms", "Switch · PS5");
    edit("myScore", "4.5");
    act("submit", "");
    wait_for(app, "game metadata", || !ui.get_busy()).await;
    act("tab", "record");
    wait_for(app, "personal record", || !ui.get_busy()).await;
    let marked = |key: &str| ui.get_items().iter().any(|f| f.key == key && f.marked);
    for key in [
        "status:playing",
        "ownedPlatform:PC",
        "ownedPlatform:PS5",
        "status:",
    ] {
        act("pick", key);
        wait_for(app, "personal edit", || !ui.get_busy()).await;
        assert!(marked(key), "{} {}", key, ui.get_notice());
    }
    act("close", "");
    let db = rusqlite::Connection::open(folder.join("asset-edits/library.sqlite")).unwrap();
    let game:String=db.query_row("SELECT id FROM collections WHERE name='별을 따라서' AND platforms='Switch · PS5' AND my_score=4.5",[],|r|r.get(0)).unwrap();
    act("open", &game);
    wait_for(app, "reopen game", || !ui.get_busy()).await;
    act("tab", "record");
    wait_for(app, "reopen game record", || !ui.get_busy()).await;
    assert!(marked("ownedPlatform:PS5") && marked("status:"));
    capture(app, &folder.join("work-record.jpg"));
    act("close", "");
    drop(db);
    act("new", "manga");
    crate::work_editor::check_suggestions(&ui);
    capture(app, &folder.join("work-registration.jpg"));
    ui.set_draft_name("별빛 도서관 수정".into());
    act("typed", "");
    assert!(ui.get_suggesting());
    assert!(ui.get_items().iter().all(|r| !r.marked));
    act("manual", "");
    assert!(!ui.get_suggesting());
    ui.set_draft_name("별빛 도서관".into());
    ui.set_draft_note("첫 소장".into());
    act("submit", "");
    wait_for(app, "new work", || !ui.get_busy()).await;
    assert_eq!(ui.get_title(), "별빛 도서관", "{}", ui.get_notice());
    assert!(ui
        .get_items()
        .iter()
        .any(|f| f.key == "description" && f.value == "첫 소장"));
    edit("author", "서하");
    edit("myScore", "4.5");
    act("submit", "");
    wait_for(app, "edited work", || !ui.get_busy()).await;
    assert!(
        ui.get_items()
            .iter()
            .any(|f| f.key == "author" && f.original == "서하"),
        "{}",
        ui.get_notice()
    );
    capture(app, &folder.join("work-edit.jpg"));
    // Use the generated PC catalog only. Neither of these releases has a cover or a live ISBN.
    let db = rusqlite::Connection::open(folder.join("asset-edits/library.sqlite")).unwrap();
    let id: String = db
        .query_row(
            "SELECT id FROM collections WHERE name='별빛 도서관'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.execute(r#"INSERT INTO collection_external_bindings
        (collection_id,provider,external_id,provider_config_json,provider_data_json,last_synced_at,created_at,updated_at)
        VALUES (?1,'kakao','pc-sample','{"version":1,"query":"별빛","groupFingerprint":"","knownItemIds":[]}','{}','2026-01-01','t','t')"#,
        [&id]).unwrap();
    for (number, date) in [(1, "2020-01-01"), (2, "2099-01-01")] {
        db.execute("INSERT INTO collection_volumes(id,collection_id,volume_number,edition_index,sort_order,created_at,updated_at)
            VALUES ('pc-vol-'||?2,?1,?2,0,?2,'t','t')",rusqlite::params![&id,number]).unwrap();
        db.execute("INSERT INTO collection_volume_sources(collection_id,volume_number,provider,provider_item_id,title,publication_date,provider_data_json,created_at,updated_at)
            VALUES (?1,?2,'kakao','pc-'||?2,'별빛',?3,'{}','t','t')",rusqlite::params![&id,number,date]).unwrap();
    }
    drop(db);
    act("close", "");
    app.invoke_show_work(-1, id.clone().into());
    wait_for(app, "opened created manga", || {
        app.get_work_info().id == id.as_str()
    })
    .await;
    capture(app, &folder.join("work-overview.jpg"));
    act("inspect", "books");
    wait_for(app, "manga ownership", || !ui.get_busy()).await;
    assert_eq!(ui.get_page(), "books", "{}", ui.get_notice());
    assert!(ui
        .get_items()
        .iter()
        .any(|r| r.key == "count" && r.value.is_empty()));
    for n in ["3", "0"] {
        edit("count", n);
        act("submit", "");
        wait_for(app, "save owned count", || !ui.get_busy()).await;
        assert!(
            ui.get_items()
                .iter()
                .any(|r| r.key == "count" && r.original == n),
            "{}",
            ui.get_notice()
        );
    }
    assert!(ui
        .get_items()
        .iter()
        .any(|r| r.key == "volumes" && r.value.contains("미소장 1권")));
    act("pick", "watch");
    wait_for(app, "Kakao subscription", || !ui.get_busy()).await;
    assert!(
        ui.get_items().iter().any(|r| r.key == "watch" && r.marked),
        "{}",
        ui.get_notice()
    );
    capture(app, &folder.join("work-books.jpg"));
    act("tab", "more");
    capture(app, &folder.join("work-manage.jpg"));
    act("pick", "trash");
    assert_eq!(ui.get_page(), "trash");
    capture(app, &folder.join("work-trash.jpg"));
    act("back", "");
    assert_eq!(ui.get_page(), "more");
    act("pick", "scan");
    wait_for(app, "no ISBN", || ui.get_scan_status().is_empty()).await;
    assert!(ui.get_notice().contains("ISBN"), "{}", ui.get_notice());
    act("pick", "range");
    wait_for(app, "volume range", || !ui.get_busy()).await;
    edit("min", "4");
    edit("max", "7");
    act("pick", "restart");
    act("submit", "");
    wait_for(app, "save volume range", || !ui.get_busy()).await;
    act("tab", "range");
    wait_for(app, "read volume range", || !ui.get_busy()).await;
    assert!(
        ui.get_items()
            .iter()
            .any(|r| r.key == "restart" && r.marked),
        "{}",
        ui.get_notice()
    );
    assert!(ui
        .get_items()
        .iter()
        .any(|r| r.key == "min" && r.value == "4"));
    act("tab", "presentation");
    act("pick", "showcase");
    wait_for(app, "work showcase", || !ui.get_busy()).await;
    assert_eq!(ui.get_page(), "presentation");
    assert!(
        ui.get_items()
            .iter()
            .any(|f| f.key == "showcase" && f.label.contains("제외")),
        "{}",
        ui.get_notice()
    );
    act("tab", "provider");
    wait_for(app, "provider state", || !ui.get_busy()).await;
    assert!(
        ui.get_items().iter().any(|f| f.key == "find:kakao"),
        "{}",
        ui.get_notice()
    );
    act("pick", "find:mangadex");
    assert_eq!(ui.get_page(), "search");
    capture(app, &folder.join("work-search.jpg"));
    act("tab", "assets");
    wait_for(app, "work assets", || !ui.get_busy()).await;
    edit("query", "png");
    act("submit", "");
    wait_for(app, "asset search", || !ui.get_busy()).await;
    let key = ui
        .get_items()
        .iter()
        .find(|r| r.key.starts_with("asset:"))
        .unwrap()
        .key;
    for linked in [true, false] {
        act("pick", &key);
        if linked {
            wait_for(app, "in-viewer image", || {
                ui.get_still().size().width > 0 || ui.get_preview_error()
            })
            .await;
            assert!(!ui.get_preview_error());
            capture(app, &folder.join("work-media.jpg"));
        }
        act("submit", "");
        wait_for(app, "work membership", || !ui.get_busy()).await;
        assert!(
            ui.get_items()
                .iter()
                .any(|r| r.key == key && r.marked == linked),
            "{}",
            ui.get_notice()
        );
    }
    act("close", "");
    assert!(!ui.get_opened());
    app.invoke_navigate_back();
    assert!(!app.get_work_dialog());
    use slint::platform::PointerEventButton::{Left, Right};
    let category = app.get_work_category();
    app.invoke_show_works();
    app.invoke_choose_works(1);
    wait_for(app, "editable bookcase", || {
        app.get_book_runs().iter().any(|r| r.tiles.row_count() > 0)
    })
    .await;
    let x = app.get_sidebar_width() + 32.;
    let target = app.get_work_rows().row_data(0).unwrap().id;
    crate::desktop_check::click(app, x, 160., Right);
    assert!(app.get_work_menu());
    capture(app, &folder.join("work-context.jpg"));
    crate::desktop_check::click(app, x + 65., 361., Left);
    wait_for(app, "context edit", || ui.get_opened() && !ui.get_busy()).await;
    assert!(ui.get_docked() && !app.get_work_menu());
    assert_eq!(ui.get_page(), "info");
    assert_eq!(app.get_work_info().id, target);
    capture(app, &folder.join("work-context-edit.jpg"));
    act("close", "");
    app.invoke_navigate_back();
    app.invoke_choose_works(category);
    app.invoke_navigate_back();
    assert!(!app.get_works_open());
    act("new", "manga");
    act("manual", "");
    ui.set_draft_name("겨울 정원".into());
    act("submit", "");
    wait_for(app, "unlinked manga", || !ui.get_busy()).await;
    act("close", "");
    let db = rusqlite::Connection::open(folder.join("asset-edits/library.sqlite")).unwrap();
    db.execute(r#"UPDATE collection_external_bindings SET provider_data_json='{"volumes":[{"volumeNumber":1},{"volumeNumber":3}]}' WHERE collection_id=?1 AND provider='kakao'"#,[&id]).unwrap();
    app.invoke_show_works();
    app.invoke_choose_works(1);
    wait_for(app, "manga shelf before review", || {
        !app.get_works_loading()
    })
    .await;
    crate::desktop_check::click(app, 84., 478., Left);
    wait_for(app, "Kakao review list", || {
        ui.get_opened() && !ui.get_busy()
    })
    .await;
    for (bucket, title) in [("unlinked", "겨울 정원"), ("partial", "별빛 도서관")] {
        act("tab", bucket);
        let target = || {
            ui.get_items()
                .iter()
                .find(|f| f.label == title)
                .unwrap_or_else(|| panic!("{} {} {}", title, ui.get_page(), ui.get_notice()))
        };
        if bucket == "partial" {
            assert!(target().value.contains("2, 4권 누락"), "{}", target().value);
            capture(app, &folder.join("kakao-list.jpg"));
        }
        act("pick", &target().key);
        act("pick", "find");
        assert_eq!(ui.get_page(), "search");
        assert!(ui
            .get_items()
            .iter()
            .any(|f| f.key == "query" && !f.value.is_empty()));
        act("back", "");
        act("pick", "change");
        wait_for(app, "exclude from review", || !ui.get_busy()).await;
        act("tab", "excluded");
        act("pick", &target().key);
        act("pick", "change");
        wait_for(app, "review again", || !ui.get_busy()).await;
        act("tab", bucket);
        assert_eq!(target().label, title);
    }
    act("close", "");
    app.invoke_navigate_back();
    assert_eq!(db.query_row("SELECT min_volume,max_volume,restart_numbering FROM collection_volume_ranges WHERE collection_id=?1",[&id],
        |r|Ok((r.get::<_,i64>(0)?,r.get::<_,i64>(1)?,r.get::<_,bool>(2)?))).unwrap(),(4,7,true));
    crate::work_editor::check_kakao_selection(app);
    println!("Kakao review buckets, search handoff, dismissal and restore passed");
    crate::work_editor::check_favorites(app, folder).await;
    app.invoke_show_works();
    app.invoke_choose_works(4);
    wait_for(app, "AV shelf", || !app.get_works_loading()).await;
    crate::desktop_check::click(app, 812., 26., Left);
    assert!(ui.get_opened() && ui.get_registering() && ui.get_manual());
    assert_eq!(ui.get_items().row_count(), 0);
    ui.set_draft_name("유리 온실".into());
    ui.set_draft_note("자료 정리".into());
    act("typed", "");
    assert!(!ui.get_suggesting());
    capture(app, &folder.join("av-new.jpg"));
    act("submit", "");
    wait_for(app, "manual AV registration", || !ui.get_busy()).await;
    assert_eq!(ui.get_page(), "info", "{}", ui.get_notice());
    act("close", "");
    wait_for(app, "AV shelf refreshed", || {
        !app.get_works_loading() && app.get_work_rows().iter().any(|w| w.title == "유리 온실")
    })
    .await;
    let av_id:String=db.query_row("SELECT id FROM collections WHERE name='유리 온실' AND type='av' AND description='자료 정리'",[],|r|r.get(0)).unwrap();
    act("open", &av_id);
    wait_for(app, "manual AV reopening", || !ui.get_busy()).await;
    assert!(ui
        .get_items()
        .iter()
        .any(|r| r.key == "description" && r.value == "자료 정리"));
    act("close", "");
    check_av_inbox(app, folder, &db, &av_id).await;
    check_av_artwork(app, folder, &db, &av_id).await;
    check_av_credits(app, folder, &db, &av_id).await;
    check_av_related(app, folder, &db, &av_id).await;
    app.invoke_navigate_back();
    println!("AV-only manual registration and reopening passed");
    println!(
        "Collection create, edit, context menu, connection picker and membership round trip passed"
    );
}

#[cfg(windows)]
pub(super) async fn video_in_work(app: &Trial, db: &rusqlite::Connection) {
    let ui = app.global::<crate::WorkEdit>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    act("new", "manga");
    act("manual", "");
    ui.set_draft_name("영상 연결 확인".into());
    act("submit", "");
    wait_for(app, "video fixture work", || !ui.get_busy()).await;
    act("close", "");
    let id: String = db
        .query_row(
            "SELECT id FROM collections WHERE name='영상 연결 확인'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    app.invoke_show_work(-1, id.clone().into());
    wait_for(app, "video fixture viewer", || {
        app.get_work_info().id == id.as_str()
    })
    .await;
    act("inspect", "assets");
    wait_for(app, "video asset tab", || !ui.get_busy()).await;
    let mut query = ui.get_items().row_data(0).unwrap();
    query.value = "mp4".into();
    ui.get_items().set_row_data(0, query);
    act("pick", "media:video");
    wait_for(app, "filtered clips", || !ui.get_busy()).await;
    let key = ui
        .get_items()
        .iter()
        .find(|r| r.key.starts_with("asset:"))
        .unwrap()
        .key;
    act("pick", &key);
    wait_for(app, "collection video frame", || {
        ui.get_movie() && app.get_frame_number() > 0
    })
    .await;
    act("back", "");
    wait_for(app, "collection video released", || {
        !ui.get_movie() && app.get_frame_number() == 0
    })
    .await;
    act("close", "");
    app.invoke_navigate_back();
    println!("Collection video filter, playback and return passed");
}

async fn check_av_inbox(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    av_id: &str,
) {
    assert!(!app.get_server_enabled());
    let ui = app.global::<crate::WorkEdit>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    let ready = || !ui.get_busy();
    let set = |key: &str, input: &str| {
        let (i, mut field) = ui
            .get_items()
            .iter()
            .enumerate()
            .find(|(_, f)| f.key == key)
            .unwrap();
        field.value = input.into();
        ui.get_items().set_row_data(i, field);
    };
    let media = folder.join("asset-edits/av-link-candidates");
    std::fs::create_dir_all(&media).unwrap();
    db.execute(
        r#"INSERT INTO collection_av_details(collection_id,product_code,label,genres_json)
        VALUES(?1,'TEST-0102','기존 레이블','["직접 입력","４Ｋ"]')
        ON CONFLICT(collection_id) DO UPDATE SET product_code=excluded.product_code,
        label=excluded.label,genres_json=excluded.genres_json"#,
        [av_id],
    )
    .unwrap();
    for (i, status) in ["error", "not_found", "found", "found", "found"]
        .iter()
        .enumerate()
    {
        let id = format!("00000000-0000-4000-8000-00000000000{i}");
        let code = format!("TEST-10{i}");
        let url = format!("https://www.libredmm.com/movies/{code}");
        db.execute("INSERT INTO av_link_inbox(id,request_id,product_code,normalized_code,received_at,status,source_url)
            VALUES(?1,?1,?2,?2,'2026-12-01T00:00:00Z',?3,?4)",rusqlite::params![id,code,status,url]).unwrap();
        if *status == "found" {
            let movie = serde_json::json!({"normalized_id":code,"title":format!("시험 작품 {i}"),"date":"2026-11-03T00:00:00+09:00","labels":["예시 레이블"],"makers":["작업실"],"series":"여름",
                "actresses":[{"name":"하늘"}],"directors":["봄"],"genres":["単体作品","４Ｋ","기록","単体作品"],"cover_image_url":"https://example.invalid/sample.jpg"});
            image::RgbImage::from_fn(800, 538, |x, _| {
                if x < 360 {
                    image::Rgb([220u8, 58, 42])
                } else if x < 440 {
                    image::Rgb([72, 211, 80])
                } else {
                    image::Rgb([85, 52, 223])
                }
            })
            .save(media.join(format!("{id}.jpg")))
            .unwrap();
            db.execute("INSERT INTO av_link_candidates(inbox_id,snapshot_json,jacket_path,jacket_width,jacket_height,split_x1,split_x2,names_json)
                VALUES(?1,?2,?3,800,538,360,440,'[]')",rusqlite::params![id,movie.to_string(),format!("av-link-candidates/{id}.jpg")]).unwrap();
        }
    }
    app.invoke_show_home(Default::default());
    let codes = || {
        app.get_attention()
            .iter()
            .position(|row| row.label == "AV 품번" && row.count == "5")
    };
    wait_for(app, "Home received product code count", || {
        codes().is_some() && !app.get_home_loading()
    })
    .await;
    capture(app, &folder.join("av-home.jpg"));
    app.invoke_open_home_task(codes().unwrap() as i32);
    assert!(app.get_works_open() && app.get_work_category() == 4);
    wait_for(app, "received product codes", || ui.get_opened() && ready()).await;
    assert_eq!(ui.get_page(), "av-inbox", "{}", ui.get_notice());
    capture(app, &folder.join("av-inbox.jpg"));
    act("pick", "inbox:00000000-0000-4000-8000-000000000000");
    act("pick", "fix");
    set("code", "TEST-121");
    act("submit", "");
    wait_for(app, "correct code", ready).await;
    assert!(
        ui.get_items().iter().any(|f| f.label == "TEST-121"),
        "{}",
        ui.get_notice()
    );
    act("pick", "inbox:00000000-0000-4000-8000-000000000001");
    act("pick", "retry");
    wait_for(app, "retry", ready).await;
    assert_eq!(
        db.query_row(
            "SELECT COUNT(*) FROM av_link_inbox WHERE status='queued'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        2
    );
    act("pick", "start");
    wait_for(app, "first product", ready).await;
    assert_eq!(ui.get_page(), "av-candidate", "{}", ui.get_notice());
    assert!(ui.get_items().iter().any(|f| f.key == "source"));
    act("pick", "next");
    wait_for(app, "second product", ready).await;
    assert!(ui.get_items().iter().any(|f| f.label == "시험 작품 3"));
    assert!(ui
        .get_items()
        .iter()
        .any(|f| f.label == "장르" && f.value == "단독 출연작 · 기록"));
    capture(app, &folder.join("av-candidate.jpg"));
    act("pick", "dismiss");
    act("back", "");
    assert!(media
        .join("00000000-0000-4000-8000-000000000003.jpg")
        .exists());
    act("pick", "dismiss");
    act("submit", "");
    wait_for(app, "discard candidate", ready).await;
    assert_eq!(ui.get_page(), "av-inbox", "{}", ui.get_notice());
    assert!(
        media
            .join("00000000-0000-4000-8000-000000000002.jpg")
            .exists()
            && !media
                .join("00000000-0000-4000-8000-000000000003.jpg")
                .exists()
    );
    println!("Generated product inbox, correction, retry, candidates and explicit disposal passed");

    act("pick", "inbox:00000000-0000-4000-8000-000000000002");
    wait_for(app, "existing candidate", ready).await;
    act("submit", "");
    wait_for(app, "existing destination", ready).await;
    set("query", "온실");
    act("submit", "");
    let target = format!("target:{av_id}");
    assert!(ui.get_items().iter().any(|f| f.key == target.as_str()));
    act("pick", &target);
    wait_for(app, "compare with existing", ready).await;
    assert_eq!(ui.get_page(), "av-compare", "{}", ui.get_notice());
    let checked = |key: &str| ui.get_items().iter().find(|f| f.key == key).unwrap().marked;
    assert!(!checked("work:label") && checked("work:maker") && !checked("work:genre:0"));
    act("pick", "work:maker");
    act("pick", "work:genre:0");
    capture(app, &folder.join("av-compare.jpg"));
    act("pick", "jacket");
    wait_for(app, "candidate jacket", ready).await;
    assert_eq!(ui.get_page(), "av-jacket", "{}", ui.get_notice());
    let j = app.global::<crate::AvJacket>();
    assert_eq!((j.get_x1(), j.get_x2(), j.get_spine()), (360, 440, 1));
    crate::desktop_check::drag_folder(app, (444., 325.), (454., 325.), false).await;
    crate::desktop_check::drag_folder(app, (525., 325.), (514., 325.), false).await;
    let (left, right) = (j.get_x1(), j.get_x2());
    assert!(
        left > 360 && right < 440 && right - left > 30,
        "{left} {right}"
    );
    capture(app, &folder.join("av-jacket.jpg"));
    j.set_back(0);
    act("submit", "");
    assert!(checked("work:genre:0") && !checked("work:maker"));
    act("pick", "person:0");
    wait_for(app, "credit draft", ready).await;
    set("query", "푸른 하늘");
    act("pick", "create");
    act("submit", "");
    assert_eq!(ui.get_page(), "av-confirm", "{}", ui.get_notice());
    act("back", "");
    assert!(!checked("work:maker") && checked("work:genre:0"));
    act("submit", "");
    capture(app, &folder.join("av-confirm.jpg"));
    act("submit", "");
    wait_for(app, "apply selected fields", ready).await;
    assert_eq!(ui.get_page(), "av-inbox", "{}", ui.get_notice());
    let (label,series,genres,actor):(String,String,String,String)=db.query_row(
        "SELECT d.label,d.series,d.genres_json,p.display_name FROM collection_av_details d
         JOIN collection_person_relations r ON r.collection_id=d.collection_id
         JOIN collection_people p ON p.id=r.person_id WHERE d.collection_id=?1 AND d.maker IS NULL AND r.role='performer'",
        [av_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).unwrap();
    assert_eq!(
        (label.as_str(), series.as_str(), actor.as_str()),
        ("기존 레이블", "여름", "푸른 하늘")
    );
    assert_eq!(
        serde_json::from_str::<Vec<String>>(&genres).unwrap(),
        ["직접 입력", "４Ｋ", "単体作品"]
    );

    let mut art=db.prepare("SELECT kind,relative_path FROM collection_work_artworks WHERE collection_id=?1 AND selected=1 ORDER BY kind").unwrap();
    let selected = art
        .query_map([av_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(selected.len(), 2);
    for (kind, path) in selected {
        let (width, channel) = match kind.as_str() {
            "cover" => (800 - right, 2),
            "spine" => (right - left, 1),
            _ => panic!("unexpected face {kind}"),
        };
        let img = image::open(folder.join("asset-edits").join(path))
            .unwrap()
            .to_rgb8();
        assert_eq!(img.dimensions(), (width as u32, 538));
        assert!(img.get_pixel(img.width() / 2, 269)[channel] > 180);
    }
    println!("Jacket guide dragging, chosen face sizes and source colors passed");

    act("pick", "inbox:00000000-0000-4000-8000-000000000004");
    wait_for(app, "new candidate", ready).await;
    act("submit", "");
    wait_for(app, "new destination", ready).await;
    assert!(!ui.get_items().iter().any(|f| f.key == target.as_str()));
    act("pick", "new");
    set("name", "새 작품");
    act("submit", "");
    act("submit", "");
    wait_for(app, "apply new work", ready).await;
    assert_eq!(ui.get_page(), "av-inbox", "{}", ui.get_notice());
    assert!(!ui.get_items().iter().any(|f| f.key == "start"));
    let count:i64=db.query_row("SELECT COUNT(*) FROM collections c JOIN collection_av_details d ON d.collection_id=c.id
        JOIN collection_person_relations r ON r.collection_id=c.id JOIN collection_people p ON p.id=r.person_id
        WHERE c.name='새 작품' AND d.product_code='TEST-104' AND d.maker='작업실' AND p.display_name='푸른 하늘'",[],|r|r.get(0)).unwrap();
    assert_eq!(count, 1);
    act("close", "");
    wait_for(app, "AV work from candidate", || {
        !app.get_works_loading() && app.get_work_rows().iter().any(|w| w.title == "새 작품")
    })
    .await;
    println!("Selected metadata, existing genres, credit reuse, new and existing AV works passed");
}

async fn check_av_artwork(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    id: &str,
) {
    let ui = app.global::<crate::WorkEdit>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    let ready = || !ui.get_busy();
    let selected = || {
        let mut stmt=db.prepare("SELECT kind,id FROM collection_work_artworks WHERE collection_id=?1 AND selected=1 ORDER BY kind").unwrap();
        let ids = stmt
            .query_map([id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        ids
    };
    let preserved = selected();
    act("open", id);
    wait_for(app, "AV editor", ready).await;
    act("tab", "presentation");
    assert!(ui.get_items().iter().any(|e| e.key == "av-art"));
    act("pick", "av-art");
    wait_for(app, "selected artwork", ready).await;
    assert_eq!(ui.get_page(), "av-art", "{}", ui.get_notice());
    let preview = |pos: usize| ui.get_items().row_data(pos).unwrap().art.size().width;
    assert!(preview(0) > 0 && preview(1) > 0 && preview(2) == 0);
    act("pick", "clear:spine");
    assert_eq!(preview(1), 0);
    act("pick", "keep:spine");
    assert!(preview(1) > 0);
    let path = folder.join("local-back.png");
    let arg = format!("back:{}", path.display());
    image::RgbImage::from_pixel(300, 448, image::Rgb([182u8, 115, 46]))
        .save(&path)
        .unwrap();
    act("av-file", &arg);
    wait_for(app, "local face preview", ready).await;
    assert!(preview(2) > 0, "{}", ui.get_notice());
    image::RgbImage::from_pixel(320, 448, image::Rgb([191u8, 98, 65]))
        .save(&path)
        .unwrap();
    act("submit", "");
    wait_for(app, "changed preview refused", ready).await;
    assert_eq!(ui.get_page(), "av-art");
    assert_eq!(selected(), preserved);
    act("av-file", &arg);
    wait_for(app, "new preview", ready).await;
    capture(app, &folder.join("av-artwork.jpg"));
    act("submit", "");
    wait_for(app, "selected artwork save", ready).await;
    assert_eq!(ui.get_page(), "presentation", "{}", ui.get_notice());
    let after = selected();
    assert_eq!(after[0].0, "back");
    assert_eq!(&after[1..], preserved.as_slice());
    act("pick", "av-art");
    wait_for(app, "reopen artwork", ready).await;
    assert!(preview(2) > 0 && ui.get_items().iter().all(|e| !e.marked));
    act("back", "");
    act("close", "");
    wait_for(app, "shelf after art save", || !app.get_works_loading()).await;
    println!("AV file preview, content change refusal, per-face save and reopening passed");
}

async fn check_av_credits(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    id: &str,
) {
    let ui = app.global::<crate::WorkEdit>();
    let act = |op: &str, arg: &str| ui.invoke_act(op.into(), arg.into());
    let ready = || !ui.get_busy();
    let set = |key: &str, v: &str| {
        let (index, mut f) = ui
            .get_items()
            .iter()
            .enumerate()
            .find(|(_, f)| f.key == key)
            .unwrap();
        f.value = v.into();
        ui.get_items().set_row_data(index, f);
    };
    let person:String=db.query_row("SELECT person_id FROM collection_person_relations WHERE role='performer' AND collection_id=?1",[id],|r|r.get(0)).unwrap();
    act("open", id);
    wait_for(app, "AV work", ready).await;
    act("pick", "av-details");
    wait_for(app, "current AV data", ready).await;
    assert_eq!(ui.get_page(), "av-credits", "{}", ui.get_notice());
    set("productCode", "TEST-102");
    set("label", "기록실");
    set("series", "계절");
    act("pick", "unlink:0");
    act("pick", "work:people");
    set("query", "푸른");
    act("submit", "");
    wait_for(app, "find linked performer", ready).await;
    let hit = format!("existing:{person}");
    assert!(ui.get_items().iter().any(|f| f.key == hit.as_str()));
    act("pick", &hit);
    set("credit:0", "하늘 역");
    act("pick", "work:people");
    set("query", "유리");
    act("pick", "add");
    act("pick", "up:1");
    assert!(ui
        .get_items()
        .iter()
        .any(|f| f.key == "credit:1" && f.value == "하늘 역"));
    capture(app, &folder.join("av-credits.jpg"));
    act("submit", "");
    wait_for(app, "AV details save", ready).await;
    assert_eq!(ui.get_page(), "info", "{}", ui.get_notice());
    let count:i64=db.query_row("SELECT COUNT(*) FROM collection_av_details d JOIN collection_person_relations r
        ON d.collection_id=r.collection_id JOIN collection_people p ON p.id=r.person_id
        WHERE d.collection_id=?1 AND d.product_code='TEST-102' AND d.label='기록실' AND d.series='계절' AND r.role='performer'
        AND ((r.sort_order=0 AND p.display_name='유리') OR (r.sort_order=1 AND r.person_id=?2 AND r.credit_name='하늘 역' AND p.display_name='푸른 하늘'))",
        rusqlite::params![id,person],|r|r.get(0)).unwrap();
    assert_eq!(count, 2);
    let other:i64=db.query_row("SELECT COUNT(*) FROM collection_person_relations WHERE collection_id<>?1 AND person_id=?2 AND credit_name='하늘'",
        rusqlite::params![id,person],|r|r.get(0)).unwrap();
    assert_eq!(other, 1);
    act("pick", "av-details");
    wait_for(app, "AV details reopened", ready).await;
    assert!(ui
        .get_items()
        .iter()
        .any(|f| f.key == "credit:1" && f.value == "하늘 역"));
    act("back", "");
    act("close", "");
    wait_for(app, "shelf after credit save", || !app.get_works_loading()).await;
    println!("AV code, label, series, performer reuse, order and independent credit names passed");
}

async fn check_av_related(
    app: &Trial,
    folder: &std::path::Path,
    db: &rusqlite::Connection,
    id: &str,
) {
    let other: String = db
        .query_row(
            "SELECT collection_id FROM collection_av_details WHERE product_code='TEST-104'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    db.execute(
        "UPDATE collection_av_details SET label='기록실',series='계절' WHERE collection_id=?1",
        [&other],
    )
    .unwrap();
    let av = app.global::<crate::Av>();
    app.invoke_show_work(-1, id.into());
    wait_for(app, "AV detail for related works", || {
        app.get_work_info().id == id && !app.get_work_cover_loading()
    })
    .await;
    assert!(app
        .get_work_info()
        .facts
        .iter()
        .any(|r| r.label == "시리즈" && r.value == "계절"));
    av.set_related_open(true);
    av.invoke_load_links();
    wait_for(app, "AV work links", || !av.get_related_loading()).await;
    assert!(av.get_related_ready());
    let links = av.get_work_links();
    assert_eq!(links.iter().filter(|r| r.id == other.as_str()).count(), 3);
    assert!(links.iter().any(|r| r.id == id && r.marked));
    capture(app, &folder.join("av-related.jpg"));
    av.invoke_jump_work(other.as_str().into());
    wait_for(app, "open related", || {
        app.get_work_info().id == other.as_str()
    })
    .await;
    assert_eq!(av.get_work_links().row_count(), 0);
    crate::desktop_check::click(app, 34., 28., slint::platform::PointerEventButton::Left);
    wait_for(app, "return to origin", || app.get_work_info().id == id).await;
    app.invoke_navigate_back();
    wait_for(app, "close AV work", || !app.get_work_dialog()).await;
    println!("AV related series, label, cast, work switch and Back passed");
}
