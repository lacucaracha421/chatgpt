//! Server keys are write-only. Only their presence crosses back into the UI.
mod jobs;
use super::Editor;
use crate::{Connection, Trial};
use serde_json::Value;
use slint::ComponentHandle;
use std::sync::Arc;

type Settings = Arc<dyn Fn(&str, &str, &str) -> Result<Value, String> + Send + Sync>;

pub(super) fn attach(app: &Trial, editor: Arc<Editor>) {
    jobs::bind(app, Some(editor.clone()));
    bind(
        app,
        Arc::new(move |op, endpoint, value| editor.inner.pc_cloud_settings(op, endpoint, value)),
    );
}

fn present(app: &Trial, v: &Value) {
    let ui = app.global::<Connection>();
    let saved = v["address"].as_str().unwrap_or_default();
    ui.set_saved(saved.into());
    ui.set_address(saved.into());
    ui.set_has_api(v["api"] == true);
    ui.set_has_publisher(v["publisher"] == true);
    ui.set_receive(v["receive"] == true);
    ui.set_replicate(v["replicate"] == true);
    ui.set_held(v["held"] == true);
    ui.set_restart(v["restart"] == true);
    ui.set_waiting(v["waiting"].as_u64().unwrap_or_default().to_string().into());
    ui.set_notice(v["message"].as_str().unwrap_or_default().into());
    ui.set_loaded(true);
}

fn bind(app: &Trial, settings: Settings) {
    let weak = app.as_weak();
    app.global::<Connection>().on_execute(move |op| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<Connection>();
        if ui.get_busy()
            || !app.get_server_ready()
            || !app.get_settings_open()
            || app.get_private_mode()
            || ui.get_page() == 0
        {
            return;
        }
        if op != "load" && !ui.get_loaded() {
            return;
        }
        let value = match op.as_str() {
            "load" | "test" | "hold" | "release" | "delete-api" | "delete-publisher" => {
                String::new()
            }
            "address" => ui.get_address().trim().to_owned(),
            "api" | "publisher" => {
                let value = ui.get_secret().to_string();
                ui.set_secret(Default::default());
                ui.set_edit_key(Default::default());
                if value.trim().is_empty() {
                    ui.set_notice("키 입력 필요".into());
                    return;
                }
                value
            }
            "receive" | "replicate" => {
                let enabled = if op == "receive" {
                    ui.get_receive()
                } else {
                    ui.get_replicate()
                };
                if enabled { "off" } else { "on" }.to_owned()
            }
            _ => return,
        };
        let origin = ui.get_saved().to_string();
        let work = settings.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        ui.set_busy(true);
        ui.set_notice(Default::default());
        std::thread::spawn(move || {
            let _ = tx.send(work(&op, &origin, &value));
        });
        let weak = app.as_weak();
        slint::spawn_local(async move {
            let result = rx
                .await
                .unwrap_or_else(|_| Err("연결 설정 처리 중단".into()));
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Connection>();
            ui.set_busy(false);
            if ui.get_page() == 0 || app.get_private_mode() || !app.get_settings_open() {
                return;
            }
            match result {
                Ok(data) => present(&app, &data),
                Err(reason) => ui.set_notice(reason.into()),
            }
        })
        .unwrap();
    });
}

pub(crate) fn check_access(app: &Trial) {
    jobs::bind(app, None);
    use serde_json::json;
    let sample = std::sync::Mutex::new(
        json!({"address":"https://example.invalid","api":true,"publisher":false,"replicate":true}),
    );
    bind(
        app,
        Arc::new(move |op, origin, value| {
            let mut s = sample.lock().unwrap();
            if op != "load" && s["address"] != origin {
                return Err("대상 변경".into());
            }
            s["message"] = json!("");
            match op {
                "load" => {}
                "address" => s["address"] = json!(value),
                "api" | "publisher" => s[op] = json!(!value.is_empty()),
                "test" => s["message"] = json!("연결됨 · 서버 수집 대기 2건"),
                "hold" => s["held"] = json!(true),
                "release" => s["restart"] = json!(true),
                "receive" | "replicate" => s[op] = json!(value == "on"),
                _ => return Err("시험 동작 확인 필요".into()),
            }
            Ok(s.clone())
        }),
    );
}
