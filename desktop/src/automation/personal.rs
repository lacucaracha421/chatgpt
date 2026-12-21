use super::{editor, text, Arc, Automation, ComponentHandle, Editor, PathBuf, Rc, RefCell, Trial};
use app_lib::library::PersonalBatch;
use slint::Image;
use std::sync::Mutex;

pub(super) fn attach(
    app: &Trial,
    root: PathBuf,
    writer: Rc<dyn Fn() -> Option<Arc<Editor>>>,
    held: Rc<RefCell<Option<Arc<Editor>>>>,
) {
    let weak = app.as_weak();
    let batch = Arc::new(Mutex::new(PersonalBatch::default()));
    app.global::<Automation>().on_decide(move |command, value| {
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<Automation>();
        if ui.get_busy()
            || !app.get_auto_assets()
            || !app.get_allow_asset_edit()
            || app.get_private_mode()
            || app.get_safe_only()
            || app.get_catalog_error()
        {
            return;
        }
        let op = command.to_string();
        let arg = if op == "setup" {
            let Some(file) = rfd::FileDialog::new()
                .set_title("개인 분류용 Python 선택")
                .add_filter("Python", &["exe"])
                .pick_file()
            else {
                return;
            };
            file.to_string_lossy().into_owned()
        } else {
            value.to_string()
        };
        ui.set_busy(true);
        ui.set_note(
            match op.as_str() {
                "scan" => "개인 이력 학습 및 후보 분석 중…",
                "one" | "bulk" => "분류 상태 확인 중…",
                _ => "",
            }
            .into(),
        );
        let current = writer();
        let root = root.clone();
        let state = batch.clone();
        let (send, receive) = futures_channel::oneshot::channel();
        std::thread::spawn(move || {
            let result = editor(Some(root.clone()), current)
                .map_err(str::to_owned)
                .and_then(|owner| {
                    let data = state
                        .lock()
                        .map_err(|_| "분석 목록 다시 열기 필요".to_owned())?
                        .run(&owner.inner, &op, &arg)
                        .map_err(|error| error.to_string())?;
                    let load = |key: &str| {
                        data["row"][key]
                            .as_str()
                            .and_then(|id| crate::organizer::load(&root, id, false))
                    };
                    let main = load("asset");
                    let example = load("example");
                    Ok((owner, data, main, example))
                });
            let _ = send.send(result);
        });
        let weak = weak.clone();
        let held = held.clone();
        slint::spawn_local(async move {
            let result = receive.await;
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Automation>();
            ui.set_busy(false);
            let (owner, data, main, example) = match result {
                Ok(Ok(result)) => result,
                Ok(Err(error)) => {
                    ui.set_note(error.into());
                    return;
                }
                Err(_) => {
                    ui.set_note("개인 분류 실행 실패".into());
                    return;
                }
            };
            held.replace(Some(owner));
            if data["changed"].as_u64().unwrap_or_default() > 0 {
                ui.set_revision(ui.get_revision().wrapping_add(1));
            }
            if app.get_private_mode() || app.get_safe_only() {
                ui.set_decision_total(0);
                ui.set_decision_image(Image::default());
                ui.set_decision_example(Image::default());
                ui.set_note(Default::default());
                return;
            }
            ui.set_note(text(&data["note"]));
            ui.set_decision_kind(text(&data["kind"]));
            ui.set_decision_history(data["history"] == true);
            ui.set_decision_total(data["total"].as_i64().unwrap_or_default() as i32);
            ui.set_decision_position(data["position"].as_i64().unwrap_or_default() as i32);
            ui.set_decision_bulk(data["bulk"].as_i64().unwrap_or_default() as i32);
            ui.set_decision_name(text(&data["row"]["name"]));
            ui.set_decision_score(
                (data["row"]["score"].as_f64().unwrap_or_default() * 100.).round() as i32,
            );
            ui.set_decision_image(main.map(Image::from_rgb8).unwrap_or_default());
            ui.set_decision_example(example.map(Image::from_rgb8).unwrap_or_default());
        })
        .unwrap();
    });
}
