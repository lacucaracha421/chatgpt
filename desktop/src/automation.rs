//! Automation runs on the shared desktop editor. No I/O in Slint callbacks.
use crate::{
    asset_actions::editing::editor, home_notes::Editor, Automation, BroadFallbackRow,
    RecognitionRow, RefreshTask, Trial,
};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

mod personal;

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
    let count: u64 = list.as_array().into_iter().flatten()
        .filter_map(|row| row["undoable"].as_u64()).sum();
    ui.set_undoable(count.min(i32::MAX as u64) as i32);
    ui.set_learning(learning || count > 0);
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}

fn accuracy(ui: &Automation, data: &Value) {
    let mut rows = Vec::new();
    for (index, label) in ["자동 후보", "추천 후보", "학습 인식 재검토"]
        .into_iter()
        .enumerate()
    {
        let Some(accepted) = data[index]["accepted"].as_u64() else {
            ui.set_note("판정 기록 확인 필요".into());
            return;
        };
        let Some(rejected) = data[index]["rejected"].as_u64() else {
            ui.set_note("판정 기록 확인 필요".into());
            return;
        };
        let judged = accepted + rejected;
        rows.push(crate::VerdictRow {
            name: label.into(),
            judged: judged.to_string().into(),
            accepted: accepted.to_string().into(),
            percent: if judged == 0 {
                "—".into()
            } else {
                format!("{}%", (100 * accepted + judged / 2) / judged).into()
            },
        });
    }
    ui.set_accuracy(ModelRc::new(VecModel::from(rows)));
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

fn history(ui: &Automation, status: &Value) {
    let paused = status["paused"] == true || status["automationEnabled"] == false;
    let rows = status["historyRefreshes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| {
            let done = row["processed"].as_u64().unwrap_or_default();
            let failed = row["failed"].as_u64().unwrap_or_default();
            let total = row["total"].as_u64();
            let state = match row["state"].as_str() {
                Some("failed") => "실패",
                _ if paused => "일시 정지",
                Some("running") if total.is_none() => "대상 확인 중",
                Some("running") => "갱신 중",
                _ => "대기 중",
            };
            RefreshTask {
                name: text(&row["targetName"]),
                series: text(&row["seriesName"]),
                state: state.into(),
                done: total
                    .map_or_else(|| format!("{done}장 확인"), |n| format!("{done} / {n}장"))
                    .into(),
                remaining: if total.is_some() {
                    format!("{}장", row["remaining"]).into()
                } else {
                    "집계 중".into()
                },
                failures: failed.min(i32::MAX as u64) as i32,
            }
        })
        .collect::<Vec<_>>();
    ui.set_history_rows(ModelRc::new(VecModel::from(rows)));
    ui.set_history_active(status["historyRefreshActive"] == true);
    ui.set_history_paused(paused);
    ui.set_runtime_error(status["persistentError"].is_string());
}

fn present(ui: &Automation, data: &Value) {
    let status = &data["status"];
    ui.set_available(status["automationEnabled"].is_boolean());
    ui.set_enabled(status["automationEnabled"] == true);
    ui.set_broad(status["broadFolderEnabled"] == true);
    ui.set_scoring(data["scoring"] == true);
    ui.set_configured(data["runtimeReady"] == true);
    history(ui, status);
    ui.set_status(if !ui.get_available() {
        "상태 확인 실패".into()
    } else if !ui.get_enabled() {
        "일시 정지".into()
    } else if ui.get_runtime_error() || !ui.get_configured() {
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
    let writer = Rc::new(writer);
    personal::attach(app, root.clone(), writer.clone(), held.clone());
    let generation = Rc::new(std::cell::Cell::new(0u64));
    let refreshing = Rc::new(std::cell::Cell::new(false));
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
        if op == "setup" && value.is_empty() {
            let Some(python) = rfd::FileDialog::new()
                .set_title("캐릭터 분석용 Python 실행 파일 선택")
                .add_filter("Python", &["exe"])
                .pick_file()
            else {
                return;
            };
            let Some(models) = rfd::FileDialog::new()
                .set_title("CCIP·detector 모델 폴더 선택")
                .pick_folder()
            else {
                return;
            };
            let Ok(paths) = serde_json::to_string(&[python, models]) else {
                ui.set_note("실행 파일과 모델 경로 확인 필요".into());
                return;
            };
            value = paths;
        }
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
        let polling = op == "history";
        if polling && refreshing.replace(true) {
            return;
        }
        if op != "progress" && !polling {
            preview.replace(None);
            ui.set_review_count(-1);
            ui.set_review_targets(Default::default());
        }
        if op == "backfill" && !app.get_idle_work() {
            return;
        }
        if op == "accuracy" {
            ui.set_accuracy(Default::default());
        }
        if op == "series" {
            ui.set_rows(Default::default());
            ui.set_learning(false);
        }
        if !polling {
            ui.set_busy(true);
        }
        let refreshing = refreshing.clone();
        let generation = generation.clone();
        let request = generation.get().wrapping_add(1);
        generation.set(request);
        if op != "progress" && !polling {
            ui.set_note(if op == "setup" {
                "분석 환경 검증 중…".into()
            } else if op == "tag" {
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
            if polling {
                refreshing.set(false);
            }
            if generation.get() != request {
                return;
            }
            if !polling {
                ui.set_busy(false);
            }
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
            if data.is_ok()
                && matches!(
                    op.as_str(),
                    "enabled" | "scoring" | "backfill" | "setup" | "history-pause"
                )
            {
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
                Ok(data) if op == "history" => history(&ui, &data),
                Ok(data) if op == "accuracy" => accuracy(&ui, &data),
                Ok(data) if op == "series" => rows(&ui, &data),
                Ok(data) if op == "progress" => progress(&ui, &data),
                Ok(data) if op == "clear" => {
                    ui.set_learning(false);
                    ui.set_undoable(0);
                    ui.set_note(format!("확인 전 학습 인식 분류 {data}건 해제 완료").into());
                }
                Ok(data) => present(&ui, &data),
            }
        })
        .unwrap();
    });
}
