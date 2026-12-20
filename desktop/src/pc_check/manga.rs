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
    let _catalog = catalog(&root);
    let main = rusqlite::Connection::open(root.join("library.sqlite")).unwrap();
    main.execute_batch("PRAGMA journal_mode=WAL; SELECT count(*) FROM assets;")
        .unwrap();
    let ui = app.global::<crate::Comics>();
    ui.set_editable(true);
    crate::gallery::library(app, root.clone());
    wait_for(app, "empty asset gallery", || {
        !app.get_loading() && app.get_total() == 0
    })
    .await;
    ui.set_source(0);
    ui.set_sort(3);
    app.invoke_show_comics();
    wait_for(app, "catalog visibility", || {
        !ui.get_loading() && !ui.get_policy_busy()
    })
    .await;
    assert!(ui.get_policy_ready(), "{}", ui.get_policy_error());
    assert_eq!(ui.get_hidden_categories().row_data(0), Some(true));
    assert_eq!(ui.get_rows().row_count(), 2, "{}", ui.get_notice());
    app.invoke_visit(5, "settings".into(), Default::default());
    let click =
        |x, y| crate::desktop_check::click(app, x, y, slint::platform::PointerEventButton::Left);
    delay(80).await;
    click(92., 246.);
    wait_for(app, "catalog settings", || !ui.get_schedule_busy()).await;
    delay(100).await;
    click(1080., 428.);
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
    ui.invoke_inspect(-1);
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
    crate::desktop_check::click(app, 403., 426., slint::platform::PointerEventButton::Right);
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
}
