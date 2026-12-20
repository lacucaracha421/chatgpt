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
    act("new", "manga");
    edit("name", "별빛 도서관");
    act("submit", "");
    wait_for(app, "new work", || !ui.get_busy()).await;
    assert_eq!(ui.get_title(), "별빛 도서관", "{}", ui.get_notice());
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
    println!("Collection create, edit, connection picker and membership round trip passed");
}
