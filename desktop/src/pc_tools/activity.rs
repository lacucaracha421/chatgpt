use super::*;
use app_lib::pc_activity::{self as api, Activity};
use std::cell::Cell;

#[derive(Default)]
pub(super) struct Center {
    timer: Timer,
    revision: Cell<Option<(u64, usize)>>,
    counter: Cell<u32>,
    polling: Cell<bool>,
    note: RefCell<String>,
}
fn group(a: &Activity) -> usize {
    match a.state.as_str() {
        "failed" => 0,
        "running" => 1,
        "done" => 3,
        _ => 2,
    }
}
fn route(a: &Activity) -> Option<&'static str> {
    match a.kind.as_str() {
        "transfer_send" | "transfer_receive" => Some("exchange"),
        "pc_backup" => Some("backups"),
        "metadata_import" => Some("metadata"),
        "cloud_upload" | "cloud_upload_problem" => Some("uploads"),
        "server_exchange" | "capture_fetch" => Some("issues"),
        "video_similarity" | "similarity" => Some("similarity"),
        "pc_job" | "catalog_refresh" | "card_cutouts" | "release_check" => Some("jobs"),
        s if s.starts_with("character_") => Some("jobs"),
        _ => None,
    }
}
fn row_for(a: &Activity, edit: bool, masked: bool) -> ToolRow {
    let phase = match a.state.as_str() {
        "done" => "완료",
        "failed" => "문제",
        "running" => "실행 중",
        "paused" => "일시 정지",
        _ => "대기",
    };
    let tally = if let Some(total) = a.total.filter(|n| *n > 0) {
        if a.kind.starts_with("transfer_") {
            format!(
                " · {:.1}/{:.1} MiB",
                a.done as f64 / 1048576.,
                total as f64 / 1048576.
            )
        } else {
            format!(" · {}/{total}", a.done)
        }
    } else {
        String::new()
    };
    let line = a
        .error
        .as_deref()
        .or(a.paused_reason.as_deref())
        .or(a.detail.as_deref())
        .unwrap_or("");
    let label = if masked { "작업" } else { &a.label };
    let primary = if edit && a.finished_at.is_none() && a.pausable {
        if a.state == "paused" {
            ("resume", "재개")
        } else {
            ("pause", "일시 정지")
        }
    } else if edit
        && a.state == "failed"
        && matches!(
            a.kind.as_str(),
            "pc_job" | "cloud_upload_problem" | "video_similarity"
        )
    {
        ("retry", "다시 시도")
    } else if edit && route(a).is_some() {
        ("open", "결과 열기")
    } else {
        ("detail", "상세 보기")
    };
    let secondary = if a.finished_at.is_some() {
        Some(("dismiss", "닫기"))
    } else if edit && route(a).is_some() && primary.0 != "open" {
        Some(("open", "작업 열기"))
    } else {
        None
    };
    ToolRow {
        warning: group(a) == 0,
        alternate: secondary
            .map(|(op, _)| format!("{op}:{}", a.id).into())
            .unwrap_or_default(),
        secondary: secondary.map(|(_, s)| s.into()).unwrap_or_default(),
        ..row(
            format!("{label} · {phase}{tally}"),
            if masked { "" } else { line },
            &format!("{}:{}", primary.0, a.id),
            primary.1,
        )
    }
}
fn show(app: &Trial, state: &Session, force: bool) {
    let ui = app.global::<PcTools>();
    if ui.get_page() != "activity"
        || ui.get_busy()
        || app.get_private_mode()
        || !ui.get_pending().is_empty()
    {
        return;
    }
    let mut snap = api::activity_snapshot();
    let rev = Some((snap.revision, snap.jobs.len()));
    if state.activity.revision.replace(rev) == rev && !force {
        return;
    }
    let mut counts = [0; 4];
    snap.jobs
        .sort_by_key(|a| (group(a), std::cmp::Reverse(a.started_at)));
    let mut rows = Vec::new();
    for a in snap.jobs {
        counts[group(&a)] += 1;
        rows.push(row_for(&a, app.get_allow_asset_edit(), app.get_safe_only()));
    }
    if rows.is_empty() {
        rows.push(row(
            "표시할 작업 없음",
            "최근 1시간의 완료 기록과 진행 중인 작업 표시",
            "",
            "",
        ));
    }
    let note = state.activity.note.borrow();
    present(
        app,
        "작업 센터",
        &format!(
            "문제 {} · 실행 {} · 대기 {} · 완료 {}\n{}",
            counts[0], counts[1], counts[2], counts[3], note
        ),
        rows,
    );
}
fn poll(app: &Trial, state: &Rc<Session>) {
    let Some(writer) = (state.writer)().filter(|_| app.get_server_ready()) else {
        return;
    };
    if state.activity.polling.replace(true) {
        return;
    }
    let (tx, rx) = futures_channel::oneshot::channel();
    let state = state.clone();
    std::thread::spawn(move || {
        writer.inner.pc_project_upload();
        let _ = tx.send(());
    });
    slint::spawn_local(async move {
        let _ = rx.await;
        state.activity.polling.set(false);
    })
    .unwrap();
}
pub(super) fn attach(app: &Trial, state: &Rc<Session>) {
    let weak = app.as_weak();
    let session = Rc::downgrade(state);
    state
        .activity
        .timer
        .start(TimerMode::Repeated, Duration::from_millis(550), move || {
            let (Some(app), Some(state)) = (weak.upgrade(), session.upgrade()) else {
                return;
            };
            if app.get_private_mode() || app.global::<PcTools>().get_page() != "activity" {
                return;
            }
            let n = state.activity.counter.get().wrapping_add(1);
            state.activity.counter.set(n);
            if n % 7 == 0 {
                poll(&app, &state);
            }
            show(&app, &state, false);
        });
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, op: &str) {
    let ui = app.global::<PcTools>();
    if op == "load" {
        state.activity.note.borrow_mut().clear();
        show(app, state, true);
        poll(app, state);
        return;
    }
    let Some((verb, id)) = op.split_once(':') else {
        return;
    };
    let Some(a) = api::activity_snapshot()
        .jobs
        .into_iter()
        .find(|v| v.id == id)
    else {
        show(app, state, true);
        return;
    };
    if verb == "dismiss" {
        api::dismiss_activity(a.id);
        show(app, state, true);
        return;
    }
    if verb == "detail" {
        if !app.get_safe_only() {
            let detail = a
                .error
                .or(a.paused_reason)
                .or(a.detail)
                .unwrap_or_else(|| "상세 기록 없음".into());
            ask(app, "load", &format!("{}\n{}", a.label, detail), "확인");
        }
        return;
    }
    if !app.get_allow_asset_edit() {
        return;
    }
    if verb == "open" || verb == "retry" && a.state == "failed" && a.kind == "pc_job" {
        if let Some(id) = a.key.strip_prefix("pc-job:") {
            jobs::select(app, state, id, verb == "retry");
            return;
        }
        let Some(page) = route(&a) else { return };
        match page {
            "similarity" => {
                ui.invoke_close();
                app.invoke_visit(5, "similarity".into(), Default::default());
            }
            "metadata" if app.get_safe_only() => {}
            _ => {
                let weak = app.as_weak();
                slint::Timer::single_shot(Duration::ZERO, move || {
                    if let Some(app) = weak
                        .upgrade()
                        .filter(|a| a.get_settings_open() && !a.get_private_mode())
                    {
                        app.global::<PcTools>().invoke_open(page.into());
                    }
                });
            }
        }
        return;
    }
    if !matches!(verb, "pause" | "resume" | "retry") {
        return;
    }
    let root = state.root.clone();
    let writer = (state.writer)();
    let online = app.get_server_ready();
    let cloud = a.kind.starts_with("cloud_upload");
    let op = verb.to_owned();
    let state = state.clone();
    run(
        app,
        "작업 상태 변경 중",
        move |_| {
            let editor = crate::asset_actions::editing::editor(Some(root), writer)?;
            Ok(editor.inner.pc_activity_control(&a.id, &op, online)?)
        },
        move |app, ()| {
            if cloud {
                app.invoke_sync_now();
                poll(app, &state);
            }
            state
                .activity
                .note
                .replace("작업 상태 변경 요청 완료".into());
            show(app, &state, true);
        },
    );
}
