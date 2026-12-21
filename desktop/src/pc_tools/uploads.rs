use super::*;
use crate::asset_actions::editing::editor;
use serde_json::Value;
use std::cell::Cell;

#[derive(Default)]
pub(super) struct Manager {
    timer: Timer,
    polling: Cell<bool>,
    generation: Cell<u64>,
    last: RefCell<Value>,
}

pub(super) fn count(p: &Value, key: &str) -> u64 {
    p[key].as_u64().unwrap_or_default()
}
pub(super) fn remaining(p: &Value) -> u64 {
    ["queued", "preparing", "uploading", "committing"]
        .into_iter()
        .map(|k| count(p, k))
        .sum()
}
fn display(app: &Trial, state: &Session, data: Value) {
    let p = &data["progress"];
    let enabled = app.get_server_ready()
        && p["replicationEnabled"] == true
        && !data["endpoint"].as_str().unwrap_or_default().is_empty();
    let held = p["syncHeld"] == true;
    let paused = p["controlState"] == "paused";
    let active = p["controlState"] == "running";
    let pending = remaining(p);
    let failures = count(p, "failed");
    let step = if !enabled {
        "서버 연결 설정 필요"
    } else if held {
        "보내기 보류 중"
    } else if paused {
        "일시 정지"
    } else if active || pending > 0 {
        "전송 중"
    } else if failures > 0 {
        "실패 항목 확인 필요"
    } else {
        "대기"
    };
    let mut rows = vec![row(
        format!(
            "{step} · 완료 {}개 / 전체 {}개",
            count(p, "completed"),
            count(p, "totalAssets")
        ),
        format!(
            "대기 {} · 준비 {} · 전송 {} · 반영 {}",
            count(p, "queued"),
            count(p, "preparing"),
            count(p, "uploading"),
            count(p, "committing")
        ),
        "load",
        "새로고침",
    )];
    if paused || active || pending > 0 {
        rows.push(ToolRow {
            disabled: !enabled || (paused && held),
            ..row(
                "전송 제어",
                "현재 파일을 마친 뒤 다음 파일부터 적용",
                if paused { "resume" } else { "pause" },
                if paused {
                    "이어서 실행"
                } else {
                    "일시 정지"
                },
            )
        });
    }
    if failures > 0 || !p["lastError"].is_null() {
        rows.push(ToolRow {
            warning: true,
            disabled: !enabled || held || failures == 0,
            ..row(
                format!("실패 {failures}개"),
                p["lastError"]
                    .as_str()
                    .unwrap_or("실패 항목만 대기열에 다시 등록"),
                "retry",
                "실패 재시도",
            )
        });
    }
    rows.push(row(
        "전체 라이브러리 사전 점검",
        "원본·썸네일·분류 확인 · 대기열 변경 없음",
        "check",
        "사전 점검",
    ));
    let report = &data["report"];
    if report.is_object() {
        rows.push(row(
            format!(
                "준비됨 {}개 · 동기화 완료 {}개",
                count(report, "readyAssets"),
                count(report, "alreadyReplicated")
            ),
            format!(
                "전체 {} · 원본 누락 {} · 썸네일 준비 {} · 문제 {}",
                count(report, "totalAssets"),
                count(report, "missingOriginals"),
                count(report, "thumbnailWorkRequired"),
                count(report, "problemAssets")
            ),
            "",
            "",
        ));
        rows.push(ToolRow {
            disabled: !enabled || held || paused || active || count(report, "totalAssets") == 0,
            ..row(
                "전체 업로드 준비",
                "확인 후 기존 서버로 미전송 자료 등록",
                "prepare",
                "시작 검토",
            )
        });
    }
    rows.push(ToolRow {
        disabled: !enabled || held,
        ..row(
            "중단된 업로드 복구",
            "중단된 전송과 대기열에서 누락된 파일 확인",
            "reconcile",
            "복구 검토",
        )
    });
    let note = data["note"]
        .as_str()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| {
            data["endpoint"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("이 PC의 업로드 기록")
        });
    present(app, "업로드 점검·복구", note, rows);
    state.uploads.last.replace(data);
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, action: &str) {
    let previous = state.uploads.last.borrow().clone();
    let server = app.get_server_ready();
    match action {
        "prepare" if server && previous["report"].is_object() => {
            ask(app,"start",&format!("{}에 현재 라이브러리의 미전송 자료를 업로드합니다. 기존 부분 전송 범위를 전체로 바꾸고 다시 점검한 뒤 시작합니다.",previous["endpoint"].as_str().unwrap_or_default()),"업로드 시작");
            return;
        }
        "reconcile" if server => {
            ask(app,"recover","중단된 항목과 누락된 항목을 현재 전송 범위에 다시 등록합니다. 일시 정지 상태는 유지됩니다.","대기열 복구");
            return;
        }
        "check" | "load" | "pause" | "resume" | "recover" | "start" | "retry" => {}
        _ => return,
    }
    if action == "load" {
        present(app, "업로드 점검·복구", "상태 확인 중", Vec::new());
    }
    state
        .uploads
        .generation
        .set(state.uploads.generation.get().wrapping_add(1));
    let root = state.root.clone();
    let writer = (state.writer)();
    let action = action.to_owned();
    let wake = server && matches!(action.as_str(), "start" | "retry" | "recover" | "resume");
    let state = state.clone();
    run(
        app,
        if action == "check" || action == "start" {
            "전체 라이브러리 점검 중"
        } else {
            "업로드 상태 확인 중"
        },
        move |_| {
            let owner = editor(Some(root), writer)?;
            Ok(owner.inner.pc_uploads(&action, &previous, server)?)
        },
        move |app, data| {
            if wake {
                app.invoke_sync_now();
            }
            if app.global::<PcTools>().get_page() == "uploads" && !app.get_private_mode() {
                display(app, &state, data);
            }
        },
    );
}

pub(super) fn attach(app: &Trial, state: &Rc<Session>) {
    let weak = app.as_weak();
    let session = Rc::downgrade(state);
    state
        .uploads
        .timer
        .start(TimerMode::Repeated, Duration::from_secs(3), move || {
            let (Some(app), Some(state)) = (weak.upgrade(), session.upgrade()) else {
                return;
            };
            let ui = app.global::<PcTools>();
            if app.get_private_mode()
                || ui.get_page() != "uploads"
                || ui.get_busy()
                || !ui.get_pending().is_empty()
            {
                return;
            }
            let prev = state.uploads.last.borrow().clone();
            if !prev.is_object() || state.uploads.polling.replace(true) {
                return;
            }
            let epoch = state.uploads.generation.get();
            let weak = app.as_weak();
            let root = state.root.clone();
            let writer = (state.writer)();
            let (tx, rx) = futures_channel::oneshot::channel();
            std::thread::spawn(move || {
                let next = editor(Some(root), writer)
                    .and_then(|owner| owner.inner.pc_uploads("poll", &prev, false));
                let _ = tx.send(next);
            });
            slint::spawn_local(async move {
                let result = rx.await;
                state.uploads.polling.set(false);
                let (Some(app), Ok(Ok(mut data))) = (weak.upgrade(), result) else {
                    return;
                };
                let ui = app.global::<PcTools>();
                if epoch != state.uploads.generation.get()
                    || app.get_private_mode()
                    || ui.get_busy()
                    || ui.get_page() != "uploads"
                    || !ui.get_pending().is_empty()
                {
                    return;
                }
                if data["progress"] != state.uploads.last.borrow()["progress"] {
                    data["note"] = state.uploads.last.borrow()["note"].clone();
                    display(&app, &state, data);
                }
            })
            .unwrap();
        });
}
