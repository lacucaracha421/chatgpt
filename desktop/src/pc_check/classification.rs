//! Generated catalog only. Exercise the desktop event handlers and Slint window.
use super::{capture, delay, press, wait_for};
use crate::{
    AssetActions, Classification, IndexTree, Management, Promotion, SeriesHub, Transfer, Trial,
};
use slint::platform::Key;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::path::Path;
use std::time::Instant;

fn benchmark() -> bool {
    std::env::var("LAKOMICS_CHECK_CLASSIFICATION").as_deref() == Ok("bench")
}

pub(super) fn prepare(root: &Path, db: &rusqlite::Connection) -> (String, String, String) {
    let series: String = db
        .query_row(
            "SELECT id FROM classification_entries WHERE name='Folder 64'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    // Use the registered series path so that both placement and undo run
    // through the same native editor as real gallery selections.
    let e = crate::home_notes::Editor::for_assets(root).unwrap();
    e.inner.edit_series("register", &series, "", "").unwrap();
    e.inner
        .edit_series("group-create", &series, "", "전쟁")
        .unwrap();
    let group: String = db
        .query_row(
            "SELECT id FROM character_groups WHERE series_id=?1",
            [series.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    let asset: String = db
        .query_row(
            "SELECT asset_id FROM asset_classifications WHERE classification_id=?1",
            [series.as_str()],
            |r| r.get(0),
        )
        .unwrap();
    let saved = e.inner.character_action(
        "create",
        &serde_json::json!({
            "seriesId":series.as_str(), "displayName":"몰디르", "groupId":group, "assetIds":[asset]
        }),
    ).unwrap();
    let source = saved["id"].as_str().unwrap().to_owned();
    let bench = benchmark();
    for i in 1..if bench { 145 } else { 20 } {
        let name = if !bench && (2..=3).contains(&i) {
            format!("인물 {i:02} · 긴 머리와 하늘색 장식")
        } else {
            format!("인물 {i:02}")
        };
        e.inner
            .edit_series("create", &series, if i < 4 { &group } else { "" }, &name)
            .unwrap();
    }
    (series, asset, source)
}

pub(super) async fn check(
    app: &Trial,
    folder: &Path,
    db: &rusqlite::Connection,
    (series, asset, source): (String, String, String),
) {
    let registered = app
        .get_folders()
        .iter()
        .find(|f| f.id.as_str() == series && f.series)
        .unwrap();
    let name = registered.name;
    let series = registered.id;
    if benchmark() {
        measure(app, folder, db, &series, &name, &source).await;
        return;
    }
    app.invoke_visit(2, series.clone(), name);
    let h = app.global::<SeriesHub>();
    let c = app.global::<Classification>();
    let p = app.global::<Promotion>();
    let ready = || !app.get_loading() && !app.get_series_loading() && h.get_editable();
    wait_for(app, "V3 20 characters", || {
        ready() && h.get_members().row_count() == 20
    })
    .await;
    assert!(h.get_large() && h.get_peek_id().is_empty());
    let before = app.get_grid_height();
    capture(app, &folder.join("v3-gallery.jpg"));
    let x = app.get_sidebar_width() + 60.;
    let top = app.get_view_height() - 35. - before;
    let hover = |y| {
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(x, y),
            });
    };
    let group = h.get_groups().row_data(0).unwrap().id.to_string();
    hover(top - 26.);
    wait_for(app, "V3 group hover", || h.get_peek_id().as_str() == group).await;
    hover(top + 40.);
    delay(260).await;
    assert_eq!(h.get_peek_people().row_count(), 4);
    assert_eq!(before, app.get_grid_height());
    capture(app, &folder.join("v3-hover.jpg"));
    crate::desktop_check::click(app, x, top + 40., slint::platform::PointerEventButton::Left);
    wait_for(app, "V3 source", || {
        ready() && h.get_current().id.as_str() == source && app.get_total() == 1
    })
    .await;
    app.set_menu_index(0);
    capture(app, &folder.join("v3-context.jpg"));
    app.set_menu_index(-1);
    let open =
        || h.invoke_classify_batch(ModelRc::new(VecModel::from(vec![0i32])), "classify".into());
    open();
    wait_for(app, "V3 choices", || c.get_opened() && !c.get_busy()).await;
    assert!(
        c.get_correcting() && c.get_people().row_count() == 19,
        "{}",
        c.get_feedback()
    );
    capture(app, &folder.join("v3-move.jpg"));
    c.set_query("페르히타".into());
    c.invoke_run("filter".into(), -1);
    c.invoke_run("enter".into(), -1);
    wait_for(app, "V3 creation", || p.get_ready() && !p.get_busy()).await;
    assert_eq!(p.get_name(), "페르히타");
    assert_eq!(p.get_count(), 1);
    delay(160).await;
    capture(app, &folder.join("v3-character.jpg"));
    p.invoke_run("submit".into(), -1);
    assert_eq!(p.get_layer(), "move");
    capture(app, &folder.join("v3-create-review.jpg"));
    c.invoke_back();
    assert!(p.get_layer().is_empty() && !p.get_saving());
    c.invoke_run("tab".into(), 2);
    assert_eq!(c.get_people().row_count(), 4);
    c.invoke_run("check".into(), 0);
    c.invoke_run("check".into(), 1);
    assert_eq!(c.get_selected(), 2);
    capture(app, &folder.join("v3-group.jpg"));
    c.invoke_run("group-transfer".into(), -1);
    assert_eq!(c.get_overlay(), "transfer");
    capture(app, &folder.join("v3-group-review.jpg"));
    c.invoke_back();
    assert_eq!(c.get_selected(), 2);
    c.invoke_run("tab".into(), 1);
    assert_eq!(p.get_name(), "페르히타");
    c.invoke_run("tab".into(), 0);
    c.set_query("인물 01".into());
    c.invoke_run("filter".into(), -1);
    c.invoke_run("enter".into(), -1);
    assert_eq!(c.get_overlay(), "confirm");
    assert!(c.get_move_to().contains("인물 01"));
    capture(app, &folder.join("v3-move-review.jpg"));
    press(app, Key::Escape);
    assert!(c.get_opened() && c.get_overlay().is_empty() && !c.get_writing());
    assert_eq!(c.get_query(), "인물 01");
    c.invoke_run("assign".into(), 0);
    assert_eq!(c.get_overlay(), "confirm");
    delay(60).await;
    press(app, Key::Return);
    wait_for(app, "V3 moved", || {
        !c.get_opened() && ready() && app.get_total() == 0
    })
    .await;
    assert!(app.global::<AssetActions>().get_batch_undo());
    c.invoke_run("undo".into(), -1);
    wait_for(app, "V3 assignment undo", || {
        ready() && app.get_total() == 1
    })
    .await;
    let restored: String = db
        .query_row(
            "SELECT target_id FROM character_relations WHERE asset_id=?1",
            [asset],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(restored, source);

    // Character identity review must work without an image selection or group.
    let ungrouped = h
        .get_members()
        .iter()
        .find(|m| m.name == "인물 04")
        .unwrap();
    assert!(ungrouped.group_id.is_empty());
    h.invoke_select("character".into(), ungrouped.id.clone());
    wait_for(app, "ungrouped character", || {
        ready() && h.get_current().id == ungrouped.id
    })
    .await;
    h.invoke_classify_batch(ModelRc::default(), "open".into());
    wait_for(app, "ungrouped edit", || {
        c.get_opened() && p.get_editing() && p.get_ready()
    })
    .await;
    assert_eq!(c.get_count(), 0);
    p.set_name("몰디르".into());
    assert!(p.get_conflict());
    c.invoke_run("duplicate".into(), -1);
    wait_for(app, "ungrouped merge preview", || !c.get_busy()).await;
    assert!(!c.get_merge_summary().is_empty(), "{}", c.get_feedback());
    assert_eq!(c.get_destination(), "전쟁");
    capture(app, &folder.join("v3-ungrouped-review.jpg"));
    c.invoke_back();
    c.invoke_run("close".into(), -1);
    group_drop(app, folder, db, &series).await;
    println!("V3 hover, move confirmation, undo and ungrouped merge review passed");
}

/// Make a group from the folder menu, then drop an image on it in the sidebar.
async fn group_drop(app: &Trial, folder: &Path, db: &rusqlite::Connection, series: &str) {
    let m = app.global::<Management>();
    let row = |id: &str| app.get_folders().iter().find(|f| f.id == id).unwrap();
    wait_for(app, "folder menu ready", || {
        !app.get_loading() && app.get_folders_ready()
    })
    .await;
    let name = row(series).name;
    let blank = slint::SharedString::default;
    m.invoke_open(
        false,
        series.into(),
        name,
        blank(),
        blank(),
        false,
        false,
        40.,
        200.,
    );
    delay(80).await;
    capture(app, &folder.join("series-menu.jpg"));
    m.invoke_action("create-group".into());
    wait_for(app, "characters for a group", || {
        !m.get_members_loading() && m.get_members().row_count() > 1
    })
    .await;
    let people = m.get_members();
    assert!(people.iter().all(|p| p.name != "몰디르"), "already grouped");
    m.invoke_pick_member(0);
    m.invoke_pick_member(1);
    assert_eq!(m.get_picked(), 2);
    m.set_value("리글로스".into());
    delay(80).await;
    capture(app, &folder.join("group-create.jpg"));
    m.invoke_submit();
    wait_for(app, "saved group", || {
        m.get_op().is_empty() && !app.get_loading() && app.get_folders_ready()
    })
    .await;
    let group: String = db
        .query_row(
            "SELECT g.id FROM character_groups g JOIN character_group_members m ON m.group_id=g.id
             WHERE g.name='리글로스' GROUP BY g.id HAVING count(*)=2",
            [],
            |r| r.get(0),
        )
        .unwrap();

    // Drag an image out of another folder with the pointer, then repeat the
    // drop on the group that already holds it.
    let (outside, place): (String, String) = db
        .query_row(
            "SELECT asset_id,classification_id FROM asset_classifications WHERE classification_id<>?1",
            [series],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let place = row(&place);
    app.invoke_visit(2, place.id, place.name);
    wait_for(app, "outside image", || {
        !app.get_loading() && app.get_total() == 1
    })
    .await;
    let tree = app.global::<IndexTree>();
    let opened = ModelRc::new(VecModel::from(vec![series.into()]));
    tree.set_opened_folders(opened.clone());
    delay(300).await;
    let shown = tree.invoke_sidebar(app.get_folders(), tree.get_groups());
    let line = tree
        .invoke_project(shown.clone(), opened, blank())
        .iter()
        .position(|r| shown.row_data(r.source as usize).unwrap().group_key == group.as_str())
        .expect("group in the sidebar");
    let t = app.global::<Transfer>();
    let target = (76., 243. + line as f32 * 34.);
    crate::desktop_check::drag_folder(app, (280., 155.), target, false).await;
    assert!(t.get_open() && t.get_count() == 1);
    assert_eq!(
        (t.get_key().as_str(), t.get_owner().as_str()),
        (group.as_str(), series)
    );
    for message in ["그룹에 넣음", "이미 이 그룹에"] {
        if !t.get_open() {
            app.invoke_visit(5, "0".into(), Default::default());
            wait_for(app, "all images", || {
                !app.get_loading() && app.get_total() == 2
            })
            .await;
            let index = (0..2)
                .find(|i| app.global::<AssetActions>().invoke_asset_id(*i) == outside.as_str())
                .unwrap();
            // The pointer still rests on the first drop.
            t.set_px(0.);
            t.set_py(0.);
            t.invoke_start(ModelRc::new(VecModel::from(vec![index])));
            t.set_key(group.as_str().into());
            t.set_owner(series.into());
            t.invoke_release();
            wait_for(app, "group drop prompt", || t.get_open()).await;
        }
        delay(80).await;
        if message == "그룹에 넣음" {
            capture(app, &folder.join("group-drop.jpg"));
        }
        t.invoke_confirm();
        wait_for(app, "group drop", || !t.get_saving() && !app.get_loading()).await;
        assert!(!t.get_open(), "{}", t.get_problem());
        let shown = app.global::<AssetActions>().get_message();
        assert!(shown.contains(message), "{shown}");
        let (extras, moved): (i32, bool) = db
            .query_row(
                "SELECT (SELECT count(*) FROM character_relations r JOIN character_targets t ON t.id=r.target_id
                   WHERE t.role='extras' AND t.extras_group_id=?1 AND r.asset_id=?2),
                 EXISTS(SELECT 1 FROM asset_classifications WHERE asset_id=?2 AND classification_id=?3)",
                [group.as_str(), outside.as_str(), series],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((extras, moved), (1, true));
    }
    println!("Group from the folder menu and a drop on it passed");
}

// Exercise the real pointer destinations and editor against a large generated
// shelf. Only the ingested image is moved. The rest supply counts and covers.
async fn measure(
    app: &Trial,
    folder: &Path,
    db: &rusqlite::Connection,
    series: &str,
    name: &str,
    source: &str,
) {
    let root = folder.join("asset-edits");
    let thumb: String = db
        .query_row(
            "SELECT thumbnail_relative_path FROM assets LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let tx = db.unchecked_transaction().unwrap();
    tx.execute_batch("WITH RECURSIVE seq(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM seq WHERE n<2880),
        images AS (SELECT n,printf('%064x',n) AS h FROM seq)
        INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,thumbnail_relative_path,byte_size,width,height,collected_at)
        SELECT printf('bench-%04d',n),h,'image','photo.png','assets/00/'||h||'.png',
          'thumbnails/00/'||h||'.webp',100,64,48,'2026-01-01T00:00:00Z' FROM images;").unwrap();
    tx.execute(
        "INSERT INTO asset_classifications SELECT id,?1 FROM assets WHERE id LIKE 'bench-%'",
        [series],
    )
    .unwrap();
    tx.execute("WITH people AS (SELECT id,row_number() OVER (ORDER BY display_name) AS n FROM character_targets WHERE id<>?1)
        INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,created_at)
        SELECT p.id,a.id,a.id,a.content_hash,'accepted','fixture','{}',a.collected_at FROM assets a
        JOIN people p ON p.n=1+(CAST(substr(a.id,7) AS INTEGER)-1)/20 WHERE a.id LIKE 'bench-%'",[source]).unwrap();
    tx.commit().unwrap();
    let thumbs = root.join("thumbnails/00");
    std::fs::create_dir_all(&thumbs).unwrap();
    let bytes = std::fs::read(root.join(thumb)).unwrap();
    for n in 1..=2880 {
        std::fs::write(thumbs.join(format!("{n:064x}.webp")), &bytes).unwrap();
    }
    let h = app.global::<SeriesHub>();
    let c = app.global::<Classification>();
    let ready = || !app.get_loading() && !app.get_series_loading() && h.get_editable();
    let start = Instant::now();
    app.invoke_visit(2, series.into(), name.into());
    wait_for(app, "large shelf", || {
        ready() && h.get_members().row_count() == 145
    })
    .await;
    println!("Shelf ready in {} ms", start.elapsed().as_millis());
    let other = h
        .get_members()
        .iter()
        .find(|r| r.name == "인물 01")
        .unwrap()
        .id;
    for i in 1..=5 {
        delay(150).await;
        let start = Instant::now();
        h.invoke_select("character".into(), other.clone());
        wait_for(app, "character", || {
            ready() && h.get_current().id == other && app.get_total() == 20
        })
        .await;
        let visit = start.elapsed();
        let start = Instant::now();
        h.invoke_select("character".into(), source.into());
        wait_for(app, "source", || {
            ready() && h.get_current().id == source && app.get_total() == 1
        })
        .await;
        let back = start.elapsed();
        let start = Instant::now();
        h.invoke_classify_batch(ModelRc::new(VecModel::from(vec![0i32])), "classify".into());
        wait_for(app, "choices", || c.get_opened() && !c.get_busy()).await;
        let choices = start.elapsed();
        c.set_query("인물 01".into());
        c.invoke_run("filter".into(), -1);
        let start = Instant::now();
        c.invoke_run("enter".into(), -1);
        assert_eq!(c.get_overlay(), "confirm");
        c.invoke_run("confirm".into(), -1);
        wait_for(app, "saved", || !c.get_opened()).await;
        let saved = start.elapsed();
        wait_for(app, "moved", || ready() && app.get_total() == 0).await;
        let moved = start.elapsed();
        assert_eq!(
            h.get_members()
                .iter()
                .find(|r| r.id == other)
                .unwrap()
                .count,
            21
        );
        let start = Instant::now();
        c.invoke_run("undo".into(), -1);
        wait_for(app, "restored", || ready() && app.get_total() == 1).await;
        let undo = start.elapsed();
        assert_eq!(
            h.get_members()
                .iter()
                .find(|r| r.id == other)
                .unwrap()
                .count,
            20
        );
        println!(
            "Round {i} ms: open={} return={} choices={} saved={} move={} undo={}",
            visit.as_millis(),
            back.as_millis(),
            choices.as_millis(),
            saved.as_millis(),
            moved.as_millis(),
            undo.as_millis()
        );
    }
}
