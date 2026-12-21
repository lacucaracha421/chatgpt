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
    drop(library);
    app.set_library(true);
    app.set_allow_asset_edit(true);
    app.set_library_location(root.to_string_lossy().as_ref().into());
    crate::pc_tools::attach(app, root.clone(), Rc::new(|| None));
    app.invoke_visit(5, "settings".into(), Default::default());
    delay(90).await;
    match case {
        "metadata" => metadata(app, folder, &db).await,
        "library" => switch(app, folder).await,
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
