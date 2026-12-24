//! Exercise real catalog reads and preferences without network access or a user catalog.
use super::{capture, delay, press, wait_for, Key, Trial};
use app_lib::library::{
    models::{CatalogScope, CatalogSearchQuery, CatalogSort},
    Library,
};
use slint::{ComponentHandle, Model};
use std::path::Path;

fn catalog(root: &Path) -> rusqlite::Connection {
    std::fs::create_dir(root).unwrap();
    let db = Library::open(root).unwrap();
    db.set_catalog_update_settings(false, 3600).unwrap();
    std::fs::create_dir_all(root.join("catalogs")).unwrap();
    let catalog = rusqlite::Connection::open(root.join("catalogs/kdata.db")).unwrap();
    catalog
        .execute_batch(
            "PRAGMA journal_mode=WAL;
        CREATE TABLE CrawlState(Key TEXT PRIMARY KEY,Value TEXT);
        CREATE TABLE Works(Id INTEGER PRIMARY KEY, Token TEXT, ParentGid INTEGER, ParentKey TEXT,
            FirstGid INTEGER, FirstKey TEXT, CurrentGid INTEGER, CurrentKey TEXT, Thumb TEXT,
            Title TEXT, TitleJpn TEXT, FileCount INTEGER, Category INTEGER, Uploader TEXT,
            Expunged INTEGER DEFAULT 0, Posted INTEGER, Updated INTEGER, Views INTEGER,
            Blocked INTEGER DEFAULT 0, FileSize INTEGER, Rating INTEGER, ThumbExtension TEXT);
        CREATE TABLE Tags(WorkId INTEGER,Namespace TEXT,Value TEXT,
            PRIMARY KEY(WorkId, Namespace, Value)) WITHOUT ROWID;
        CREATE INDEX IdxTagsLookup ON Tags(Namespace,Value);
        CREATE INDEX IdxWorksPosted ON Works(Posted DESC);
        CREATE INDEX IdxWorksRank ON Works(Expunged,Views DESC,Posted);
        INSERT INTO Works(Id,Token,Title,FileCount,Category,Posted,Views) VALUES
            (1,'one','바다',20,1,1000,90),(2,'two','바다 개정판',24,2,2000,10),
            (3,'three','별자리',12,2,1500,50);
        UPDATE Works SET ParentGid=1,ParentKey='one' WHERE Id=2;
        INSERT INTO Tags VALUES(1,'language','korean'),(2,'language','korean'),
            (3,'language','korean'),(3,'artist','sky'),(1,'artist','sea'),(2,'artist','sea');",
        )
        .unwrap();
    for i in 1..=9 {
        catalog
            .execute(
                "INSERT INTO Tags VALUES(2,'other',?1)",
                [format!("topic_{i}")],
            )
            .unwrap();
    }
    if std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("review") {
        catalog.execute_batch("INSERT OR REPLACE INTO CrawlState VALUES('lakomics.catalog.contentRevision','pairs');
            INSERT INTO Works(Id,Token,Title,TitleJpn,FileCount,Category,Posted,Views) VALUES
              (4,'four','The same blue sea','遠くに見える青い海',24,2,1000,20),
              (5,'five','The same blue sea','遠くに見える青い海',24,2,1500,30),
              (6,'six','Letters from the forest','森からの手紙',28,2,1800,5),
              (7,'seven','Letters from the forest','森からの手紙',28,2,1900,7);
            INSERT INTO Tags VALUES(4,'artist','yu'),(5,'artist','yu'),(6,'artist','wood'),(7,'artist','wood'),
              (4,'language','korean'),(5,'language','korean'),(6,'language','korean'),(7,'language','korean');").unwrap();
    }
    if std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("recovery") {
        catalog.execute_batch("INSERT INTO Works(Id,Token,Title,Expunged,CurrentGid,FileCount,Category,Posted,Views)
            VALUES(4,'four','이전 별자리',1,3,12,2,1000,30);").unwrap();
    }
    // The same policy write as the original client schedules membership preparation.
    db.set_catalog_category_hidden(1, true).unwrap();
    db.search_catalog_groups(
        CatalogSearchQuery {
            provider: Default::default(),
            language: None,
            reveal_blocked: false,
            text: String::new(),
            sort: CatalogSort::Latest,
            scope: CatalogScope::All,
            page: 0,
            page_size: 20,
        },
        |_| Ok(()),
    )
    .unwrap();
    catalog
}

pub(super) async fn run(app: &Trial, folder: &Path) {
    let root = folder.join("manga-edits");
    crate::library::comics::MACHINE_FILE
        .set(Some(folder.join("config/library-machine.json")))
        .unwrap();
    if std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("setup") {
        setup(app, folder).await;
        return;
    }
    let _catalog = catalog(&root);
    let review = std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("review");
    let main = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    main.execute_batch("PRAGMA journal_mode=WAL; SELECT count(*) FROM assets;")
        .unwrap();
    main.execute("INSERT INTO online_catalog_bookmarks(provider,work_id,created_at) VALUES('kHentai','2','2026-12-01')",[]).unwrap();
    let ui = app.global::<crate::Comics>();
    ui.set_editable(true);
    crate::gallery::library(app, root.clone());
    wait_for(app, "empty asset gallery", || {
        !app.get_loading() && app.get_total() == 0
    })
    .await;
    if std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("pick") {
        picks(app, folder, &root, &main).await;
        return;
    }
    ui.set_source(0);
    ui.set_sort(3);
    app.invoke_show_comics();
    wait_for(app, "catalog visibility", || {
        !ui.get_loading() && !ui.get_policy_busy()
    })
    .await;
    assert!(ui.get_policy_ready(), "{}", ui.get_policy_error());
    if std::env::var("LAKOMICS_CHECK_MANGA_EDITS").as_deref() == Ok("recovery") {
        recovery(app, folder, &main).await;
        return;
    }
    if review {
        review_pairs(app, folder, &main).await;
        return;
    }
    assert_eq!(ui.get_hidden_categories().row_data(0), Some(true));
    assert_eq!(ui.get_rows().row_count(), 2, "{}", ui.get_notice());
    app.invoke_visit(5, "settings".into(), Default::default());
    let click =
        |x, y| crate::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    delay(80).await;
    click(92., 212.);
    wait_for(app, "catalog settings", || !ui.get_schedule_busy()).await;
    delay(100).await;
    click(1080., 444.);
    delay(70).await;
    wait_for(app, "manage hidden categories", || !ui.get_policy_busy()).await;
    ui.invoke_block_tag("artist".into(), "sky".into(), true);
    wait_for(app, "blocked tag", || {
        !ui.get_policy_busy() && !ui.get_loading()
    })
    .await;
    assert_eq!(
        ui.get_blocked_tags().row_count(),
        1,
        "{}",
        ui.get_policy_error()
    );
    assert_eq!(ui.get_rows().row_count(), 1);
    capture(app, &folder.join("manga-visibility.jpg"));
    press(app, Key::Escape);
    if app.get_settings_open() {
        press(app, Key::Escape);
    }
    assert!(!app.get_settings_open());
    ui.set_reveal_hidden(true);
    ui.invoke_load(0);
    wait_for(app, "include hidden results", || !ui.get_loading()).await;
    assert_eq!(ui.get_rows().row_count(), 2);
    let pair = ui.get_rows().iter().position(|t| t.versions == 2).unwrap();
    ui.invoke_inspect(pair as i32);
    wait_for(app, "hidden edition", || !ui.get_fetching()).await;
    assert_eq!(ui.get_choices().row_count(), 2);
    assert_eq!(
        main.query_row(
            "SELECT count(*) FROM online_catalog_blocked_tags",
            [],
            |r| r.get::<_, i32>(0)
        )
        .unwrap(),
        1
    );
    let first = ui
        .get_choices()
        .iter()
        .position(|book| book.work_id == "1")
        .unwrap();
    ui.invoke_select_edition(first as i32);
    ui.invoke_prefer_edition(true);
    wait_for(app, "manual representative", || !ui.get_saving()).await;
    assert_eq!(ui.get_preferred(), "1", "{}", ui.get_notice());
    capture(app, &folder.join("manga-preferred.jpg"));
    press(app, Key::Escape);
    wait_for(app, "reload representative", || {
        !ui.get_loading() && ui.get_selected() < 0
    })
    .await;
    let pair = ui.get_rows().iter().position(|t| t.versions == 2).unwrap();
    assert_eq!(ui.get_rows().row_data(pair).unwrap().work_id, "1");
    ui.invoke_inspect(pair as i32);
    wait_for(app, "saved preference", || !ui.get_fetching()).await;
    assert_eq!(ui.get_preferred(), "1");
    ui.invoke_prefer_edition(false);
    press(app, Key::Escape);
    wait_for(app, "restore default after immediate Back", || {
        !ui.get_saving() && !ui.get_loading() && ui.get_selected() < 0
    })
    .await;
    assert_eq!(
        ui.get_rows()
            .iter()
            .find(|t| t.versions == 2)
            .unwrap()
            .work_id,
        "2"
    );
    wait_for(app, "frequent tags", || {
        ui.get_index_rows().iter().any(|r| r.more)
    })
    .await;
    assert!(!ui.get_index_rows().iter().any(|r| r.extra));
    ui.set_all_tags(true);
    let tag = ui.get_index_rows().iter().find(|r| r.extra).unwrap();
    let name = tag.raw.clone();
    ui.invoke_pin_link(tag);
    wait_for(app, "pin tag", || {
        !ui.get_saving() && ui.get_links().iter().any(|r| r.pinned)
    })
    .await;
    let pin = ui.get_index_rows().iter().find(|r| r.pinned).unwrap();
    assert_eq!(pin.raw, name);
    capture(app, &folder.join("manga-pinned.jpg"));
    ui.invoke_pin_link(pin);
    wait_for(app, "unpin tag", || {
        !ui.get_saving() && !ui.get_links().iter().any(|r| r.pinned)
    })
    .await;
    assert!(ui.get_index_rows().iter().any(|r| r.extra && r.raw == name));
    ui.set_all_tags(false);
    println!("Edition preference, automatic restore and manga index pins passed");
    let single = ui
        .get_rows()
        .iter()
        .position(|t| t.title == "별자리")
        .unwrap();
    ui.invoke_inspect(single as i32);
    wait_for(app, "blocked credit", || {
        ui.get_tags().iter().any(|t| t.raw == "sky")
    })
    .await;
    let tag = ui.get_tags().iter().find(|t| t.raw == "sky").unwrap();
    assert!(ui.invoke_blocked(ui.get_blocked_tags(), tag.filter));
    capture(app, &folder.join("manga-blocked.jpg"));
    // The artist chip now sits in the scroll pane beside the fixed cover.
    crate::desktop_check::click(
        app,
        app.get_view_width() / 2. + 8.,
        app.get_view_height() / 2. - 26.,
        slint::platform::PointerEventButton::Right,
    );
    wait_for(app, "unblock credit", || !ui.get_policy_busy()).await;
    assert_eq!(
        ui.get_blocked_tags().row_count(),
        0,
        "{}",
        ui.get_policy_error()
    );
    ui.invoke_hide_category(1, false);
    wait_for(app, "unhide category", || !ui.get_policy_busy()).await;
    assert_eq!(
        ui.get_hidden_categories().row_data(0),
        Some(false),
        "{}",
        ui.get_policy_error()
    );
    ui.invoke_inspect(-1);
    press(app, Key::Escape);
    assert!(!ui.get_reveal_hidden());
    println!("Manga category hiding, tag blocking, temporary reveal and edition access passed");
    local(app, folder, &main).await;
}

fn png(path: &Path, red: u8) {
    image::RgbImage::from_pixel(144, 192, image::Rgb([red, 88, 149]))
        .save(path)
        .unwrap();
}

async fn local(app: &Trial, folder: &Path, main: &rusqlite::Connection) {
    let ui = app.global::<crate::Comics>();
    let books = folder.join("books");
    for (name, title, artist, number) in
        [("day", "낮 10", "가람", 321), ("night", "낮 2", "지우", 0)]
    {
        let dir = books.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("info.txt"),
            format!("제목: {title}\n작가: {artist}\n갤러리 넘버: {number}\n"),
        )
        .unwrap();
        png(&dir.join("1.png"), 63);
    }
    png(&books.join("night/2.png"), 100);
    main.execute(
        "UPDATE library_settings SET manga_root='/old-pc/portable/books' WHERE singleton=1",
        [],
    )
    .unwrap();
    app.invoke_visit(5, "settings".into(), Default::default());
    delay(70).await;
    crate::desktop_check::click(app, 90., 144., slint::platform::PointerEventButton::Left);
    delay(70).await;
    wait_for(app, "other computer path", || !ui.get_local_busy()).await;
    assert_eq!(
        ui.get_local_other(),
        "/old-pc/portable/books",
        "{}",
        ui.get_local_message()
    );
    ui.invoke_local_action("folder".into(), books.to_str().unwrap().into());
    wait_for(app, "new manga folder", || !ui.get_local_busy()).await;
    assert_eq!(
        ui.get_local_root(),
        books.to_str().unwrap(),
        "{}",
        ui.get_local_message()
    );
    assert!(ui.get_local_other().is_empty());
    assert_eq!(
        main.query_row(
            "SELECT manga_root FROM library_settings WHERE singleton=1",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "/old-pc/portable/books"
    );
    assert_eq!(
        Library::manga_root_on(main, crate::library::comics::machine_file().unwrap()).unwrap(),
        Some(books.clone())
    );
    capture(app, &folder.join("local-settings.jpg"));
    press(app, Key::Escape);
    ui.set_source(2);
    ui.set_sort(0);
    app.invoke_show_comics();
    wait_for(app, "open local manga", || {
        !ui.get_loading() && !ui.get_policy_busy()
    })
    .await;
    ui.invoke_local_action("scan".into(), Default::default());
    wait_for(app, "manga scan", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert_eq!(ui.get_rows().row_count(), 2, "{}", ui.get_local_message());
    let id = ui
        .get_rows()
        .iter()
        .find(|r| r.title == "낮 10")
        .unwrap()
        .local_id;
    let cover = books.join(".lakomics-thumbs").join(format!("{id}.webp"));
    let red = || {
        ui.get_rows()
            .iter()
            .find(|r| r.local_id == id)
            .and_then(|item| item.cover.to_rgba8())
            .and_then(|buf| buf.as_bytes().first().copied())
            .unwrap_or(0)
    };
    wait_for(app, "scanned cover", || red() > 0).await;
    let original = red();
    let first = std::fs::read(&cover).unwrap();
    png(&books.join("day/1.png"), 155);
    ui.invoke_local_action("cover".into(), id.clone());
    wait_for(app, "single manga cover", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    let second = std::fs::read(&cover).unwrap();
    assert_ne!(first, second);
    wait_for(app, "refreshed cover in the grid", || red() > original).await;
    let updated = red();
    png(&books.join("day/1.png"), 202);
    ui.invoke_local_action("cover".into(), Default::default());
    wait_for(app, "all manga covers", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert_ne!(second, std::fs::read(&cover).unwrap());
    assert!(!ui.get_local_retry());
    wait_for(app, "current covers", || {
        red() > updated && ui.get_rows().iter().all(|item| item.cover.size().width > 0)
    })
    .await;
    delay(300).await;
    capture(app, &folder.join("local-covers.jpg"));
    println!("Machine-local manga folder, scan and single/all cover refresh passed");
    assert_eq!(ui.get_local_folders().row_count(), 3);
    for (sort, expected) in [(1, "낮 2"), (2, "낮 10"), (3, "낮 2")] {
        ui.set_sort(sort);
        ui.invoke_load(0);
        wait_for(app, "local sort", || !ui.get_loading()).await;
        assert_eq!(ui.get_rows().row_data(0).unwrap().title, expected);
    }
    assert!(ui.get_rows().row_data(0).unwrap().gallery.is_empty());
    ui.set_text("ㄱㄹ".into());
    ui.invoke_select_folder("day".into());
    wait_for(app, "filter by folder and Korean author", || {
        !ui.get_loading()
    })
    .await;
    assert_eq!(ui.get_rows().row_count(), 1);
    assert_eq!(
        ui.get_rows().row_data(0).unwrap().gallery,
        "https://k-hentai.org/r/321"
    );
    ui.set_text(Default::default());
    ui.invoke_load(0);
    wait_for(app, "only selected folder", || !ui.get_loading()).await;
    assert_eq!(ui.get_rows().row_count(), 1);
    ui.invoke_inspect(0);
    ui.invoke_read(0);
    wait_for(app, "local reader destination", || {
        ui.get_page() == 0 && !ui.get_reading()
    })
    .await;
    assert!(!ui.get_page_failed());
    app.window()
        .dispatch_event(slint::platform::WindowEvent::PointerMoved {
            position: slint::LogicalPosition::new(100., 20.),
        });
    delay(260).await;
    capture(app, &folder.join("local-reader.jpg"));
    press(app, Key::Escape);
    press(app, Key::Escape);
    ui.invoke_select_folder(Default::default());
    wait_for(app, "all local titles", || !ui.get_loading()).await;
    assert_eq!(ui.get_rows().row_count(), 2);
    let night = ui.get_rows().iter().position(|t| t.pages == 2).unwrap() as i32;
    ui.invoke_inspect(night);
    ui.invoke_read(1);
    wait_for(app, "local reading position", || {
        !ui.get_reading() && ui.get_continuing().row_data(0) == Some(night)
    })
    .await;
    press(app, Key::Escape);
    press(app, Key::Escape);
    delay(180).await;
    capture(app, &folder.join("local-continue.jpg"));
    crate::desktop_check::click(
        app,
        app.get_workspace_rail() + 74.,
        111.,
        slint::platform::PointerEventButton::Left,
    );
    wait_for(app, "continue exact local book", || {
        ui.get_selected() == night && ui.get_page() == 1 && !ui.get_reading()
    })
    .await;
    press(app, Key::Escape);
    press(app, Key::Escape);
    println!("Local title, author, page count, folder, Korean initials and original gallery destination passed");
    let original = books.join("night");
    let moved = folder.join("relocated-night");
    std::fs::rename(&original, &moved).unwrap();
    for returned in [true, false] {
        ui.set_cleanup_open(true);
        ui.invoke_check_missing(false);
        wait_for(app, "missing local folder", || !ui.get_local_busy()).await;
        assert_eq!(
            ui.get_missing().row_count(),
            1,
            "{}",
            ui.get_cleanup_error()
        );
        assert_eq!(ui.get_missing_count(), 0);
        assert_eq!(ui.get_missing().row_data(0).unwrap().raw, "night");
        ui.invoke_pick_missing(0);
        assert_eq!(ui.get_missing_count(), 1);
        if returned {
            std::fs::rename(&moved, &original).unwrap();
        } else {
            capture(app, &folder.join("local-missing.jpg"));
        }
        ui.invoke_check_missing(true);
        wait_for(app, "orphan check and backup", || {
            !ui.get_local_busy() && !ui.get_loading()
        })
        .await;
        if returned {
            assert!(!ui.get_cleanup_error().is_empty());
            assert_eq!(
                main.query_row("SELECT COUNT(*) FROM manga_series", [], |r| r
                    .get::<_, i32>(0))
                    .unwrap(),
                2
            );
            std::fs::rename(&original, &moved).unwrap();
        }
    }
    assert!(!ui.get_cleanup_open(), "{}", ui.get_cleanup_error());
    assert_eq!(ui.get_rows().row_count(), 1);
    assert!(moved.join("1.png").is_file() && books.join("day/1.png").is_file());
    let backups = folder.join("manga-edits/backups");
    let file = std::fs::read_dir(backups)
        .unwrap()
        .flatten()
        .find(|item| {
            item.file_name()
                .to_string_lossy()
                .starts_with("pre-migration-")
        })
        .unwrap();
    let saved = rusqlite::Connection::open_with_flags(
        file.path(),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(
        saved
            .query_row("SELECT COUNT(*) FROM manga_series", [], |r| r
                .get::<_, i32>(0))
            .unwrap(),
        2
    );
    println!("Restored folder protected, verified snapshot and selected orphan removal passed");
    use slint::winit_030::winit::event::WindowEvent as Native;
    let good = folder.join("forest");
    let retry = folder.join("garden");
    std::fs::create_dir(&good).unwrap();
    std::fs::create_dir(&retry).unwrap();
    png(&good.join("leaf.png"), 34);
    for path in [&good, &retry] {
        crate::drop_preview::event(app, &Native::DroppedFile(path.clone()));
    }
    assert_eq!(ui.get_import_count(), 2);
    assert!(good.is_dir() && retry.is_dir());
    capture(app, &folder.join("manga-drop.jpg"));
    ui.invoke_import_action("accept".into());
    wait_for(app, "import one of two", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert!(
        ui.get_import_undo() && ui.get_import_retry(),
        "{}",
        ui.get_import_message()
    );
    assert!(!good.exists() && books.join("forest/001.png").is_file());
    png(&retry.join("flower.png"), 82);
    ui.invoke_import_action("retry".into());
    wait_for(app, "retry failed drop", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert!(
        !ui.get_import_retry() && ui.get_import_undo(),
        "{}",
        ui.get_import_message()
    );
    assert_eq!(ui.get_rows().row_count(), 3);
    ui.invoke_import_action("undo".into());
    wait_for(app, "undo latest import", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert!(!good.exists() && retry.join("flower.png").is_file() && !books.join("garden").exists());
    assert_eq!(ui.get_rows().row_count(), 2);
    assert!(!ui.get_import_undo());
    println!("Local manga Explorer drop, partial failure, retry and last batch undo passed");
}

async fn setup(app: &Trial, folder: &Path) {
    use std::fs;
    let source = folder.join("vck");
    let data = source.join("data");
    let tags = source.join("resources/app/violet-web/packages/frontend/dist/assets");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir_all(&tags).unwrap();
    fs::write(
        tags.join("tag-ko-sample.js"),
        r#"const a={"artist:sky":"하늘"};export{a as default};"#,
    )
    .unwrap();
    let seed = catalog(&folder.join("catalog-source"));
    let file = data.join("kdata.db");
    seed.execute("VACUUM INTO ?1", [file.to_str().unwrap()])
        .unwrap();
    let bytes = fs::read(&file).unwrap();
    let root = folder.join("setup");
    let library = Library::open(&root).unwrap();
    library.set_catalog_update_settings(false, 3600).unwrap();
    drop(library);
    let main = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    main.execute_batch("PRAGMA journal_mode=WAL;SELECT count(*) FROM assets;")
        .unwrap();
    let ui = app.global::<crate::Comics>();
    ui.set_editable(true);
    crate::gallery::library(app, root.clone());
    wait_for(app, "fresh library", || {
        !app.get_loading() && app.get_total() == 0
    })
    .await;
    ui.set_source(0);
    ui.set_sort(3);
    app.invoke_show_comics();
    wait_for(app, "no installed catalog", || {
        !ui.get_loading() && !ui.get_policy_busy()
    })
    .await;
    assert!(ui.get_catalog_missing(), "{}", ui.get_policy_error());
    capture(app, &folder.join("catalog-empty.jpg"));
    ui.invoke_maintain_catalog("install".into(), source.to_str().unwrap().into());
    wait_for(app, "VCK installation", || {
        !ui.get_tools_busy() && !ui.get_loading()
    })
    .await;
    assert!(!ui.get_catalog_missing(), "{}", ui.get_tools_message());
    assert_eq!(fs::read(&file).unwrap(), bytes);
    assert_eq!(ui.get_rows().row_count(), 2, "{}", ui.get_notice());
    let catalog = rusqlite::Connection::open(root.join("catalogs/kdata.db")).unwrap();
    catalog.execute_batch("INSERT OR REPLACE INTO CrawlState(Key,Value) VALUES
        ('lakomics.catalog.kHentai.japanese.checkpoint','{}'),('lakomics.catalog.kHentai.korean.checkpoint','{}');").unwrap();
    app.invoke_visit(5, "settings".into(), Default::default());
    let click =
        |x, y| crate::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    delay(80).await;
    click(90., 212.);
    delay(60).await;
    wait_for(app, "schedule read", || !ui.get_schedule_busy()).await;
    click(966., 444.);
    delay(70).await;
    click(1086., 263.);
    delay(50).await;
    capture(app, &folder.join("catalog-tools.jpg"));
    ui.invoke_maintain_catalog("reset".into(), Default::default());
    wait_for(app, "Japanese checkpoint reset", || !ui.get_tools_busy()).await;
    let count = |key: &str| {
        catalog
            .query_row("SELECT count(*) FROM CrawlState WHERE Key=?1", [key], |r| {
                r.get::<_, i32>(0)
            })
            .unwrap()
    };
    assert_eq!(
        count("lakomics.catalog.kHentai.japanese.checkpoint"),
        0,
        "{}",
        ui.get_tools_message()
    );
    assert_eq!(count("lakomics.catalog.kHentai.korean.checkpoint"), 1);
    let cache = root.join("cache/remote-manga/catalog-thumbs");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("cover.webp"), b"cover").unwrap();
    let keep = root.join("cache/keep.txt");
    fs::write(&keep, b"other").unwrap();
    ui.invoke_maintain_catalog("clear".into(), Default::default());
    wait_for(app, "remote image cache", || !ui.get_tools_busy()).await;
    assert!(
        !cache.join("cover.webp").exists() && keep.exists(),
        "{}",
        ui.get_tools_message()
    );
    assert_eq!(
        catalog
            .query_row("SELECT count(*) FROM Works", [], |r| r.get::<_, i32>(0))
            .unwrap(),
        3
    );
    println!("Initial VCK install, intact source, Japanese-only checkpoint reset and scoped cache clear passed");
}

async fn review_pairs(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let ui = app.global::<crate::Comics>();
    let click =
        |x, y| crate::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    delay(80).await;
    click(app.get_view_width() - 165., 26.);
    delay(60).await;
    click(app.get_view_width() - 246., 167.);
    wait_for(app, "catalog review", || {
        ui.get_review_open() && !ui.get_review_busy()
    })
    .await;
    assert_eq!(
        ui.get_review_rows().row_count(),
        2,
        "{}",
        ui.get_review_message()
    );
    ui.invoke_review("generate".into(), -1);
    wait_for(app, "review generation", || !ui.get_review_busy()).await;
    assert!(ui
        .get_review_rows()
        .iter()
        .all(|row| row.state == "pending" && row.allowed));
    delay(100).await;
    capture(app, &folder.join("pairs.jpg"));
    let pair = ui.get_review_rows().row_data(0).unwrap();
    let linked = || {
        db.query_row("SELECT a.group_id=b.group_id FROM online_catalog_group_members a JOIN online_catalog_group_members b ON b.provider=a.provider WHERE a.provider='kHentai' AND a.work_id=?1 AND b.work_id=?2",[pair.left.as_str(),pair.right.as_str()],|r|r.get::<_,bool>(0)).unwrap()
    };
    click(
        app.get_view_width() / 2. + 386.,
        app.get_view_height() / 2. + 220.,
    );
    wait_for(app, "pair confirm", || {
        !ui.get_review_busy() && !ui.get_loading()
    })
    .await;
    assert!(linked(), "{}", ui.get_review_message());
    let same = ui
        .get_review_rows()
        .iter()
        .position(|r| r.state == "confirm")
        .unwrap();
    assert_eq!(same, 0);
    ui.invoke_review("split".into(), same as i32);
    wait_for(app, "pair split", || {
        !ui.get_review_busy() && !ui.get_loading()
    })
    .await;
    assert!(!linked(), "{}", ui.get_review_message());
    let other = ui
        .get_review_rows()
        .iter()
        .position(|r| r.state == "pending")
        .unwrap();
    ui.invoke_review("falsePositive".into(), other as i32);
    wait_for(app, "exclude other pair", || {
        !ui.get_review_busy() && !ui.get_loading()
    })
    .await;
    press(app, Key::Escape);
    assert!(!ui.get_review_open());
    ui.invoke_review("list".into(), -1);
    wait_for(app, "review history", || !ui.get_review_busy()).await;
    for state in ["split", "falsePositive"] {
        assert!(
            ui.get_review_rows().iter().any(|r| r.state == state),
            "{}",
            ui.get_review_message()
        );
    }
    println!("Candidate generation, group confirmation, separation, exclusion and history passed");
}

async fn recovery(app: &Trial, folder: &Path, db: &rusqlite::Connection) {
    let ui = app.global::<crate::Comics>();
    let books = folder.join("books");
    std::fs::create_dir_all(books.join("exact")).unwrap();
    let source = books.join("exact/001.png");
    png(&source, 60);
    db.execute(
        "UPDATE library_settings SET manga_root=?1 WHERE singleton=1",
        [books.to_str().unwrap()],
    )
    .unwrap();
    db.execute_batch("INSERT INTO manga_series(id,relative_path,title,author,gallery_id,page_count,thumbnail_relative_path,scanned_at,modified_at) VALUES
        ('a','exact','바다','sea','1',20,'thumb.webp','now','now'),('b','prior','바다 개정판','sea','2',24,'thumb.webp','now','now'),
        ('c','older','이전 별자리','sky','4',12,'thumb.webp','now','now'),('d','manual','미등록','local','883940',30,'thumb.webp','now','now');").unwrap();
    ui.set_source(2);
    ui.set_sort(0);
    ui.invoke_load(0);
    wait_for(app, "local recovery list", || !ui.get_loading()).await;
    let click =
        |x, y| crate::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    delay(80).await;
    click(app.get_view_width() - 165., 26.);
    delay(60).await;
    click(app.get_view_width() - 246., 176.);
    wait_for(app, "recovery preview", || {
        ui.get_recovery_open() && !ui.get_local_busy()
    })
    .await;
    assert_eq!(ui.get_recovery_total(), 4, "{}", ui.get_recovery_message());
    assert_eq!(
        (
            ui.get_recovery_exact(),
            ui.get_recovery_prior(),
            ui.get_recovery_remote()
        ),
        (2, 1, 1)
    );
    delay(90).await;
    capture(app, &folder.join("recovery.jpg"));
    let count = |query: &str| db.query_row(query, [], |r| r.get::<_, i32>(0)).unwrap();
    // The series changed after the preview. The first click must leave all listings untouched.
    db.execute("UPDATE manga_series SET gallery_id='3' WHERE id='a'", [])
        .unwrap();
    ui.invoke_recover_manga("exact".into(), -1);
    wait_for(app, "stale preview", || !ui.get_local_busy()).await;
    assert_eq!(
        count("SELECT COUNT(*) FROM manga_catalog_recovery_links"),
        0
    );
    db.execute("UPDATE manga_series SET gallery_id='1' WHERE id='a'", [])
        .unwrap();
    ui.invoke_recover_manga("preview".into(), -1);
    wait_for(app, "refreshed preview", || !ui.get_local_busy()).await;
    delay(75).await;
    capture(app, &folder.join("recovery-preview.jpg"));
    assert_eq!(count("SELECT COUNT(*) FROM manga_series"), 4);
    click(
        app.get_view_width() / 2. + 310.,
        app.get_view_height() / 2. - (app.get_view_height() - 48.).min(660.) / 2. + 139.,
    );
    wait_for(app, "apply exact", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert_eq!(ui.get_recovery_total(), 2, "{}", ui.get_recovery_message());
    assert_eq!(count("SELECT COUNT(*) FROM online_catalog_bookmarks"), 2);
    assert_eq!(count("SELECT COUNT(*) FROM online_catalog_bookmarks WHERE work_id='2' AND created_at='2026-12-01'"),1);
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM manga_catalog_recovery_links WHERE match_method='exact_active'"
        ),
        2
    );
    let historical = ui
        .get_recovery_rows()
        .iter()
        .position(|r| r.kind == 1 && r.target == "3")
        .unwrap();
    ui.invoke_recover_manga("select".into(), historical as i32);
    wait_for(app, "link successor", || {
        !ui.get_local_busy() && !ui.get_loading()
    })
    .await;
    assert_eq!(count("SELECT COUNT(*) FROM manga_catalog_recovery_links WHERE match_method='historical_lineage' AND work_id='3'"),1,"{}",ui.get_recovery_message());
    press(app, Key::Escape);
    assert_eq!(ui.get_rows().row_count(), 1);
    assert!(source.exists() && !ui.get_recovery_open());
    println!("Stale preview protection, exact matches, prior bookmarks, historical choice and local list refresh passed");
}

async fn picks(app: &Trial, folder: &Path, root: &Path, db: &rusqlite::Connection) {
    let pages = root.join("cache/remote-manga/pages/2");
    std::fs::create_dir_all(&pages).unwrap();
    for i in 1..=4u32 {
        let image = image::RgbImage::from_fn(480, 700, |x, y| {
            image::Rgb([28 + i as u8 * 25, (y / 5) as u8 + 24, (x / 4) as u8 + 50])
        });
        image
            .save_with_format(pages.join(format!("{i}.bin")), image::ImageFormat::Png)
            .unwrap();
    }
    let ui = app.global::<crate::Comics>();
    ui.set_source(2);
    ui.set_spread(false);
    app.invoke_show_home(Default::default());
    wait_for(app, "Home for recommendations", || {
        app.get_home_open() && !app.get_home_loading()
    })
    .await;
    app.invoke_pick(0);
    let suggested = || {
        app.get_manga_rows()
            .iter()
            .find(|r| r.id == "manga:kHentai:2")
    };
    wait_for(app, "online recommendations", || !app.get_pick_loading()).await;
    let r = suggested().expect("bookmarked edition in the weekly pool");
    assert_eq!(r.pages, 24);
    assert!(r.marked);
    ui.invoke_open_pick(r.id.clone());
    wait_for(app, "first catalog page", || {
        ui.get_page() == 0 && !ui.get_reading()
    })
    .await;
    assert!(!ui.get_page_failed(), "cached first page");
    assert!(ui.get_rows().row_data(0).unwrap().marked, "stored bookmark");
    ui.invoke_mark(0);
    wait_for(app, "reader bookmark", || !ui.get_saving()).await;
    assert!(!suggested().unwrap().marked, "{}", ui.get_notice());
    assert_eq!(db.query_row("SELECT count(*) FROM online_catalog_bookmarks WHERE provider='kHentai' AND work_id='2'",[],|r|r.get::<_,i64>(0)).unwrap(),0);
    ui.invoke_read(1);
    wait_for(app, "second page", || !ui.get_reading()).await;
    ui.invoke_read(3);
    wait_for(app, "last stored page", || {
        !ui.get_reading() && !ui.get_position_saving()
    })
    .await;
    assert_eq!(ui.get_page(), 3);
    assert!(!ui.get_page_failed());
    press(app, Key::Tab);
    delay(180).await;
    capture(app, &folder.join("pick-reader.jpg"));
    ui.invoke_read(4);
    wait_for(app, "uncached page", || !ui.get_reading()).await;
    assert!(ui.get_page_failed());
    app.invoke_navigate_back();
    assert_eq!(ui.get_source(), 2);
    assert!(
        app.get_home_open()
            && app.get_pick_mode() == 0
            && !ui.get_pick_reader()
            && ui.get_page() < 0
    );
    assert_eq!(
        app_lib::library::MemoEditor::catalog_position_on(db, 2).unwrap(),
        Some(4)
    );
    app.invoke_pick_next(0, 0);
    wait_for(app, "new draw with saved progress", || {
        !app.get_pick_loading()
    })
    .await;
    assert_eq!(suggested().unwrap().last_page, 4);
    capture(app, &folder.join("pick-continue.jpg"));
    ui.invoke_open_pick(r.id);
    wait_for(app, "resume from freshly read position", || {
        !ui.get_reading() && ui.get_page() == 3
    })
    .await;
    assert!(!ui.get_page_failed());
    press(app, Key::F8);
    assert!(
        app.get_private_mode()
            && ui.get_page() == -1
            && !ui.get_pick_reader()
            && ui.get_rows().row_count() == 0
    );
    println!("Catalog pick, stored bookmark, failed-page guard, resume and privacy passed");
}
