//! Automation runs on the shared desktop editor. No I/O in Slint callbacks.
use crate::{
    asset_actions::editing::editor, home_notes::Editor, Automation, BroadFallbackRow,
    RecognitionRow, Trial,
};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

fn text(value: &Value) -> SharedString {
    value.as_str().unwrap_or_default().into()
}

fn rows(ui: &Automation, list: &Value) {
    let mut learning = false;
    let rows = list
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            let c = &row["counts"];
            let status = match c["status"].as_str() {
                Some("learning") => {
                    learning = true;
                    "학습 인식"
                }
                Some("hold") => "보류",
                Some(_) => "수집 중",
                None => "",
            };
            let metric = |key: &str, auto: &str| -> SharedString {
                let n = c[auto].as_u64().unwrap_or_default();
                if n > 0 {
                    format!("{} (자동 {n})", c[key]).into()
                } else {
                    c[key].to_string().into()
                }
            };
            RecognitionRow {
                id: text(&row["id"]),
                name: text(&row["name"]),
                status: status.into(),
                reviewed: metric("reviewed", "reviewedAuto"),
                examples: c["examples"].to_string().into(),
                wrong: format!("{} / {}", metric("wrong", "wrongAuto"), c["allowed"]).into(),
            }
        })
        .collect::<Vec<_>>();
    ui.set_learning(learning);
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}

fn progress(ui: &Automation, data: &Value) {
    let running = data["running"] == true;
    ui.set_running(running);
    ui.set_progress(if data["error"].is_string() {
        "분석 실패".into()
    } else if data["preparing"] == true {
        "준비 중".into()
    } else if data["cancelled"] == true {
        "중단됨".into()
    } else if running || data["total"].as_u64().unwrap_or_default() > 0 {
        format!(
            "분석 {}장 · 건너뜀 {}장 / {}장",
            data["scored"], data["skipped"], data["total"]
        )
        .into()
    } else {
        Default::default()
    });
}

fn present(ui: &Automation, data: &Value) {
    let status = &data["status"];
    ui.set_available(status["automationEnabled"].is_boolean());
    ui.set_enabled(status["automationEnabled"] == true);
    ui.set_broad(status["broadFolderEnabled"] == true);
    ui.set_scoring(data["scoring"] == true);
    ui.set_configured(data["scoring"].is_boolean());
    ui.set_status(if !ui.get_available() {
        "상태 확인 실패".into()
    } else if !ui.get_enabled() {
        "일시 정지".into()
    } else if !status["persistentError"].is_null() {
        "분석 환경 확인 필요".into()
    } else if status["workActive"] == true {
        "분석 중".into()
    } else if status["running"] == true {
        "대기 중".into()
    } else {
        "시작 전".into()
    });
    let inbox = &data["inbox"];
    ui.set_inbox(inbox.is_object());
    ui.set_folder(text(&inbox["folder"]));
    ui.set_apply(inbox["applyTaggerReview"] == true);
    ui.set_latest(text(&data["latest"]));
    let result = &data["tagImport"];
    ui.set_tag_model(text(&result["model"]));
    ui.set_tag_import(if result.is_object() {
        let time = result["importedAt"]
            .as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%Y.%m.%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        format!(
            "이미지 {}장 · 태그 {}개 · 미등록 {}장 건너뜀    {}",
            result["taggedAssets"], result["tagRows"], result["skippedAssets"], time
        )
        .into()
    } else {
        Default::default()
    });
    ui.set_note(text(&data["message"]));
    let fallbacks = data["broadFallbacks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| BroadFallbackRow {
            folder_id: text(&row["folderId"]),
            folder_name: text(&row["folderName"]),
            target_name: text(&row["targetName"]),
            next_value: text(&row["nextValue"]),
        })
        .collect::<Vec<_>>();
    ui.set_fallbacks(ModelRc::new(VecModel::from(fallbacks)));
    progress(ui, &data["progress"]);
}

pub fn attach(
    app: &Trial,
    root: PathBuf,
    writer: impl Fn() -> Option<Arc<Editor>> + 'static,
    held: Rc<RefCell<Option<Arc<Editor>>>>,
) {
    let weak = app.as_weak();
    let preview = Rc::new(RefCell::new(None::<String>));
    app.global::<Automation>().on_run(move |action, value| {
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<Automation>();
        if !app.get_auto_assets()
            || !app.get_allow_asset_edit()
            || app.get_safe_only()
            || app.get_private_mode()
            || app.get_catalog_error()
            || ui.get_busy()
        {
            return;
        }
        let op = action.to_string();
        let mut value = value.to_string();
        if op == "folder" {
            let Some(path) = rfd::FileDialog::new()
                .set_title("자동 태그 결과 폴더")
                .pick_folder()
            else {
                return;
            };
            let Some(path) = path.to_str() else {
                ui.set_note("폴더 경로 확인 필요".into());
                return;
            };
            value = path.to_owned();
        }
        if op == "file" && value.is_empty() {
            let Some(path) = rfd::FileDialog::new()
                .set_title("자동 태그 파일 가져오기")
                .add_filter("자동 태그 파일", &["sqlite", "db"])
                .pick_file()
            else {
                return;
            };
            let Some(path) = path.to_str() else {
                ui.set_note("파일 경로 확인 필요".into());
                return;
            };
            value = path.to_owned();
        }
        if op == "accept" {
            let Some(token) = preview.borrow_mut().take() else {
                return;
            };
            value = token;
        }
        if op != "progress" {
            preview.replace(None);
            ui.set_review_count(-1);
            ui.set_review_targets(Default::default());
        }
        if op == "backfill" && !app.get_idle_work() {
            return;
        }
        if op == "series" {
            ui.set_rows(Default::default());
            ui.set_learning(false);
        }
        ui.set_busy(true);
        if op != "progress" {
            ui.set_note(if op == "tag" {
                "태깅이 끝나면 결과를 가져옵니다.".into()
            } else {
                Default::default()
            });
        }
        let current = writer();
        let directory = root.clone();
        let (tx, rx) = futures_channel::oneshot::channel();
        let command = op.clone();
        let preview = preview.clone();
        std::thread::spawn(move || {
            let result = editor(Some(directory), current).map(|owner| {
                let result = owner.inner.automation(&command, &value);
                (owner, result)
            });
            let _ = tx.send(result);
        });
        let weak = weak.clone();
        let held = held.clone();
        slint::spawn_local(async move {
            let result = rx.await.unwrap_or(Err("자동 작업 실패"));
            let Some(app) = weak.upgrade() else { return };
            let ui = app.global::<Automation>();
            ui.set_busy(false);
            let data = result.and_then(|(owner, result)| {
                held.replace(Some(owner));
                result
            });
            if matches!(
                op.as_str(),
                "import" | "tag" | "clear" | "broad" | "file" | "accept"
            ) {
                ui.set_revision(ui.get_revision().wrapping_add(1));
            }
            if matches!(op.as_str(), "enabled" | "scoring" | "backfill") {
                ui.set_restart(ui.get_restart().wrapping_add(1));
            }
            if app.get_private_mode() || app.get_safe_only() {
                return;
            }
            match data {
                Err(problem) => ui.set_note(problem.into()),
                Ok(data) if op == "preview" => {
                    let counts = &data["recommend"];
                    let count = counts["count"].as_u64().unwrap_or_default();
                    let mut targets: Vec<_> =
                        counts["targets"].as_array().into_iter().flatten().collect();
                    targets.sort_by_key(|row| std::cmp::Reverse(row["count"].as_u64()));
                    let labels = targets
                        .into_iter()
                        .map(|row| {
                            SharedString::from(format!(
                                "{}  ›  {}   {}건",
                                text(&row["seriesName"]),
                                text(&row["targetName"]),
                                row["count"]
                            ))
                        })
                        .collect::<Vec<_>>();
                    ui.set_review_targets(ModelRc::new(VecModel::from(labels)));
                    ui.set_review_count(count.try_into().unwrap_or(i32::MAX));
                    if count > 0 {
                        preview.replace(data["previewToken"].as_str().map(String::from));
                    }
                }
                Ok(data) if op == "series" => rows(&ui, &data),
                Ok(data) if op == "progress" => progress(&ui, &data),
                Ok(data) if op == "clear" => {
                    ui.set_learning(false);
                    ui.set_note(format!("확인 전 학습 인식 분류 {data}건 해제 완료").into());
                }
                Ok(data) => present(&ui, &data),
            }
        })
        .unwrap();
    });
}
