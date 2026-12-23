//! Generated catalog only. Exercise the desktop event handlers and Slint window.
use super::{capture, delay, wait_for};
use crate::{AssetActions, Classification, Promotion, SeriesHub, Trial};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::path::Path;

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
    for i in 1..20 {
        e.inner
            .edit_series(
                "create",
                &series,
                if i < 4 { &group } else { "" },
                &format!("인물 {i:02}"),
            )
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
    c.invoke_run("tab".into(), 2);
    assert_eq!(c.get_people().row_count(), 4);
    c.invoke_run("check".into(), 0);
    c.invoke_run("check".into(), 1);
    assert_eq!(c.get_selected(), 2);
    capture(app, &folder.join("v3-group.jpg"));
    c.invoke_run("tab".into(), 1);
    assert_eq!(p.get_name(), "페르히타");
    c.invoke_run("tab".into(), 0);
    c.set_query("인물 01".into());
    c.invoke_run("filter".into(), -1);
    c.invoke_run("enter".into(), -1);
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
    println!("V3 hover, selected batch, draft switching and guarded undo passed");
}
