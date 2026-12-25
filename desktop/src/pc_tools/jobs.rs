use super::*;
use crate::asset_actions::editing::editor;
use serde_json::Value;
use std::{
    cell::Cell,
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

const FIRST_UPKEEP: Duration = Duration::from_secs(60);
const UPKEEP_INTERVAL: Duration = Duration::from_secs(60 * 60);
const IDLE_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Default)]
pub(super) struct Manager {
    timer: Timer,
    checking: Cell<bool>,
    rows: RefCell<Value>,
    note: RefCell<String>,
    active: RefCell<BTreeMap<String, Arc<AtomicBool>>>,
    owner: RefCell<Option<Arc<Editor>>>,
    detail: RefCell<String>,
    retry: RefCell<Option<String>>,
    upkeep: Upkeep,
}

/// Work with no other owner in the native window.
#[derive(Default)]
struct Upkeep {
    started: Cell<Option<Instant>>,
    checked: Cell<Option<Instant>>,
    idled: Cell<Option<Instant>>,
    idle: Arc<AtomicBool>,
    busy: Cell<bool>,
    // One notice per run of failures. A later success allows the next one.
    backup_noted: Cell<bool>,
    trash_noted: Cell<bool>,
}

pub(super) fn name(id: &str) -> &'static str {
    match id {
        "catalog" => "한·일 망가 목록 갱신",
        "releaseCalendar" => "발매 일정 갱신",
        "releaseWatch" => "관심 작품 업데이트 확인",
        "launchbox" => "LaunchBox 게임 정보 갱신",
        "autoTags" => "자동 태그 가져오기",
        "characters" => "캐릭터 분석",
        "similarity" => "유사 이미지 분석",
        "videos" => "영상 미리보기 준비",
        "mangaSpines" => "만화 책등 스캔 받기",
        "cardCutouts" => "카드 누끼 만들기",
        "cloudBackfill" => "클라우드 대기열 전송",
        "backup" => "관리 정보 백업",
        "trash" => "보관 기간이 지난 휴지통 항목 삭제",
        "characterEvidenceRetention" => "지난 캐릭터 분석 기록 정리",
        "databaseOptimize" => "데이터베이스 최적화",
        _ => "작업",
    }
}
fn reason(code: &str) -> &'static str {
    match code {
        "noLibraryContent" => "대상 자료 없음",
        "noFolder" => "폴더 설정 필요",
        "noServer" => "서버 설정 필요",
        "noProviderKey" => "인식 환경 또는 서버 키 확인 필요",
        "syncHold" => "서버 보내기 보류 중",
        "busy" => "다른 작업이 끝나면 시작",
        "lightweight" => "절약 모드",
        "cooldown" => "다음 시도 대기",
        "paused" => "일시 정지됨",
        _ => "설정 확인 필요",
    }
}
fn date(v: &Value) -> String {
    v.as_str()
        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y.%m.%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "기록 없음".into())
}
fn last(job: &Value) -> String {
    let end = match job["lastOk"].as_bool() {
        Some(true) => "완료",
        Some(false) => "실패",
        None => "",
    };
    let count = job["lastCount"].as_u64().map_or(String::new(), |n| {
        if matches!(job["id"].as_str(), Some("databaseOptimize" | "backup")) {
            format!(" · {:.1} MiB", n as f64 / 1048576.)
        } else {
            format!(" · {n}개")
        }
    });
    format!("{} {end}{count}", date(&job["lastRunAt"]))
}
fn show(app: &Trial, state: &Session) {
    let manager = &state.jobs;
    let data = manager.rows.borrow();
    let Some(jobs) = data.as_array() else { return };
    let mut rows = Vec::new();
    let detail = manager.detail.borrow();
    let mut count = 0;
    for job in jobs {
        let Some(id) = job["id"].as_str() else {
            continue;
        };
        if !detail.is_empty() && detail.as_str() != id {
            continue;
        }
        let status = job["state"].as_str().unwrap_or_default();
        let active = manager.active.borrow();
        let running = status == "running" || active.contains_key(id) || job["canStop"] == true;
        let mut phase = match status {
            "unconfigured" | "waiting" => reason(
                job["waitingReason"]
                    .as_str()
                    .or(job["unconfiguredReason"].as_str())
                    .unwrap_or_default(),
            ),
            "off" => "자동 실행 꺼짐",
            "failed" => "실패",
            _ if !job["overdueSince"].is_null() => "예정 시각 지남",
            _ => "대기",
        }
        .to_owned();
        if running {
            count += 1;
            phase = if active.get(id).is_some_and(|f| !f.load(Ordering::Acquire)) {
                "중지 요청됨".into()
            } else if let Some(reason_code) = job["waitingReason"].as_str() {
                reason(reason_code).to_owned()
            } else if let (Some(done), Some(total)) = (
                job["progress"]["done"].as_u64(),
                job["progress"]["total"].as_u64(),
            ) {
                format!("실행 중 {done}/{total}")
            } else {
                "실행 중".into()
            };
        }
        let stop = running && job["canStop"] == true;
        let allowed = if running {
            stop
        } else {
            status != "unconfigured"
                && (id != "cardCutouts" || app.get_server_ready())
                && (id != "cloudBackfill" || app.get_server_ready())
                && (id != "characterEvidenceRetention" || job["pending"] != 0)
                && (id != "trash" || job["pending"].as_u64().is_some_and(|n| n > 0))
        };
        let summary = if running {
            format!(
                "대기 {}개 · 실패 {}개",
                job["pending"].as_u64().unwrap_or_default(),
                job["failed"].as_u64().unwrap_or_default()
            )
        } else if id == "databaseOptimize" {
            "완료할 때까지 라이브러리를 열어 두십시오.".to_owned()
        } else {
            last(job)
        };
        rows.push(ToolRow {
            warning: status == "failed",
            disabled: !allowed,
            alternate: if detail.is_empty() {
                format!("detail:{id}").into()
            } else {
                "list".into()
            },
            secondary: if detail.is_empty() {
                "실행 기록".into()
            } else {
                "목록".into()
            },
            ..row(
                format!("{} · {phase}", name(id)),
                summary,
                &format!("{}:{id}", if stop { "stop" } else { "run" }),
                if stop { "중지" } else { "지금 실행" },
            )
        });
        if !detail.is_empty() {
            rows.push(row("마지막 결과", last(job), "", ""));
            if let Some(err) = job["lastError"].as_str().filter(|t| !t.is_empty()) {
                rows.push(ToolRow {
                    warning: true,
                    ..row("실패 사유", err, "", "")
                });
            }
            rows.push(row(
                "다음 실행",
                if job["nextRunAt"].is_null() {
                    if id == "databaseOptimize" || job["enabled"] == false {
                        "직접 실행".into()
                    } else {
                        "실행 조건 충족 시".into()
                    }
                } else {
                    date(&job["nextRunAt"])
                },
                "",
                "",
            ));
            if job["pending"].is_number() || job["failed"].is_number() {
                rows.push(row(
                    "처리 대기와 실패",
                    format!(
                        "대기 {}개 · 실패 {}개",
                        job["pending"].as_u64().unwrap_or_default(),
                        job["failed"].as_u64().unwrap_or_default()
                    ),
                    "",
                    "",
                ));
            }
        }
    }
    let note = manager.note.borrow();
    let status = if note.is_empty() {
        format!("작업 {}개 · 실행 중 {count}개", jobs.len())
    } else {
        note.clone()
    };
    present(app, "자동 작업 관리", &status, rows);
}

fn paths() -> Option<(PathBuf, PathBuf)> {
    let path = crate::library::comics::machine_file()?.to_owned();
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    base.is_absolute()
        .then(|| (path, base.join("com.lakomics.desktop")))
}
fn refresh(app: &Trial, state: &Rc<Session>, force: bool) {
    let ui = app.global::<PcTools>();
    if ui.get_page() != "jobs" || app.get_private_mode() || state.jobs.checking.replace(true) {
        return;
    }
    let root = state.root.clone();
    let owner = (state.writer)().or_else(|| state.jobs.owner.borrow().clone());
    let state = state.clone();
    let work = move || -> JobResult<_> {
        let (settings, local) = paths().ok_or("PC 설정 경로 확인 필요")?;
        let writer = editor(Some(root), owner)?;
        let data = writer.inner.pc_jobs(&settings, &local);
        Ok((writer, data))
    };
    let weak = app.as_weak();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    slint::spawn_local(async move {
        let result = rx.await.unwrap_or_else(|_| Err("기록 확인 중단".into()));
        state.jobs.checking.set(false);
        let Some(app) = weak.upgrade() else { return };
        let ui = app.global::<PcTools>();
        if app.get_private_mode() || ui.get_page() != "jobs" {
            return;
        }
        match result {
            Ok((writer, data)) => {
                state.jobs.owner.replace(Some(writer));
                let changed = *state.jobs.rows.borrow() != data;
                state.jobs.rows.replace(data);
                if changed || force {
                    show(&app, &state);
                }
                if let Some(id) = state.jobs.retry.take() {
                    handle(&app, &state, &format!("run:{id}"));
                }
            }
            Err(error) => ui.set_status(error.into()),
        }
    })
    .unwrap();
}

/// Back up the library once a day and delete Trash items past their retention.
/// Runs behind any screen, since neither step reads or changes what is shown.
fn upkeep(app: &Trial, state: &Rc<Session>) {
    let own = &state.jobs.upkeep;
    let idle = crate::background::inactive_for(Duration::from_secs(120));
    own.idle.store(idle, Ordering::Release);
    if !app.get_auto_assets() || !app.get_allow_asset_edit() || own.busy.get() {
        return;
    }
    let started = own.started.get().unwrap_or_else(|| {
        let now = Instant::now();
        own.started.set(Some(now));
        now
    });
    if started.elapsed() < FIRST_UPKEEP || app_lib::pc_workload::restricted() {
        return;
    }
    let due = |last: &Cell<Option<Instant>>, every| last.get().is_none_or(|t| t.elapsed() >= every);
    let daily = due(&own.checked, UPKEEP_INTERVAL);
    let idle = idle && due(&own.idled, IDLE_INTERVAL);
    if !daily && !idle {
        return;
    }
    let Some((settings, local)) = paths() else {
        return;
    };
    own.busy.set(true);
    let root = state.root.clone();
    let owner = (state.writer)().or_else(|| state.jobs.owner.borrow().clone());
    let still_idle = own.idle.clone();
    let shared = owner.clone();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = editor(Some(root), owner).ok().map(|writer| {
            let done = daily.then(|| writer.inner.pc_upkeep(&settings, &local));
            if idle {
                writer.inner.pc_idle_launchbox(&settings, &local);
                writer
                    .inner
                    .pc_idle_retention(&settings, &local, &still_idle);
            }
            done
        });
        let checked = result.as_ref().is_some_and(Option::is_some);
        let _ = tx.send(result);
        // Minutes of network waits. Only the editor that stays open does this,
        // so the pass never keeps the library from another one.
        if let Some(writer) = shared.filter(|_| checked) {
            writer.inner.pc_release_checks();
        }
    });
    let weak = app.as_weak();
    let state = state.clone();
    slint::spawn_local(async move {
        let result = rx.await.ok().flatten();
        let own = &state.jobs.upkeep;
        own.busy.set(false);
        let Some(done) = result else {
            // Another editor holds the library. Wait as after a launch.
            own.started.set(None);
            return;
        };
        if idle {
            own.idled.set(Some(Instant::now()));
        }
        let Some(done) = done else { return };
        own.checked.set(Some(Instant::now()));
        let Some(app) = weak.upgrade() else { return };
        if done.deleted > 0 {
            app.invoke_request_counts();
            app.set_pending_refresh(true);
        }
        for (failed, noted, message) in [
            (
                done.backup_failed,
                &own.backup_noted,
                "관리 정보 자동 백업 실패 · 자동 작업에서 확인",
            ),
            (
                done.trash_failed,
                &own.trash_noted,
                "휴지통 만료 항목 삭제 실패 · 자동 작업에서 확인",
            ),
        ] {
            if !failed {
                noted.set(false);
            } else if !noted.get()
                && !app.get_private_mode()
                && app.global::<crate::AssetActions>().get_message().is_empty()
            {
                noted.set(true);
                crate::asset_actions::notify(&app, message, vec![]);
            }
        }
    })
    .unwrap();
}

pub(super) fn attach(app: &Trial, state: &Rc<Session>) {
    let weak = app.as_weak();
    let session = Rc::downgrade(state);
    state
        .jobs
        .timer
        .start(TimerMode::Repeated, Duration::from_secs(2), move || {
            let (Some(app), Some(state)) = (weak.upgrade(), session.upgrade()) else {
                return;
            };
            upkeep(&app, &state);
            if app.global::<PcTools>().get_page() == "jobs" {
                refresh(&app, &state, false);
            } else if state.jobs.active.borrow().is_empty() {
                state.jobs.owner.borrow_mut().take();
            }
        });
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, op: &str) {
    let manager = &state.jobs;
    if matches!(op, "load" | "list") {
        manager.detail.borrow_mut().clear();
        manager.retry.borrow_mut().take();
        if op == "load" {
            present(app, "자동 작업 관리", "기록 확인 중", vec![]);
        }
        refresh(app, state, true);
        if manager.rows.borrow().is_array() {
            show(app, state);
        }
        return;
    }
    let Some((verb, id)) = op.split_once(':') else {
        return;
    };
    if !manager
        .rows
        .borrow()
        .as_array()
        .is_some_and(|jobs| jobs.iter().any(|r| r["id"] == id))
    {
        return;
    }
    if verb == "detail" {
        manager.detail.replace(id.to_owned());
        show(app, state);
        return;
    }
    let Some(writer) = manager.owner.borrow().clone() else {
        return;
    };
    if verb == "stop" {
        if let Some(flag) = manager.active.borrow().get(id) {
            flag.store(false, Ordering::Release);
        }
        let message = writer
            .inner
            .pc_stop_job(id)
            .err()
            .unwrap_or_else(|| "중지 요청됨".into());
        manager.note.replace(message);
        show(app, state);
        return;
    }
    if !matches!(verb, "run" | "confirm") || manager.active.borrow().contains_key(id) {
        return;
    }
    if verb == "run" {
        let prompt = match id {
            "trash" => "보관 기간이 지난 항목만 영구 삭제합니다. 삭제한 파일은 복원할 수 없습니다.",
            "characterEvidenceRetention" => {
                "저장된 판정과 수동 수정을 유지하고 정리 대상인 과거 분석 기록만 삭제합니다."
            }
            "cloudBackfill" => "기존 서버로 대기 중인 파일을 한 묶음 전송합니다.",
            "cardCutouts" => {
                "서버의 카드 목록을 확인하고 필요한 모델을 내려받은 뒤 누끼 결과를 전송합니다."
            }
            _ => "",
        };
        if !prompt.is_empty() {
            ask(
                app,
                &format!("confirm:{id}"),
                prompt,
                match id {
                    "trash" => "만료 항목 영구 삭제",
                    "characterEvidenceRetention" => "과거 기록 정리",
                    "cardCutouts" => "누끼 생성 후 전송",
                    "cloudBackfill" => "한 묶음 전송",
                    _ => "지금 실행",
                },
            );
            return;
        }
    }
    let Some((settings, local)) = paths() else {
        return;
    };
    let ui = app.global::<PcTools>();
    let server = app.get_server_ready();
    let id = id.to_owned();
    let job = id.clone();
    let active = Arc::new(AtomicBool::new(true));
    manager
        .active
        .borrow_mut()
        .insert(id.clone(), active.clone());
    manager.note.replace(format!("{} · 실행 중", name(&id)));
    ui.set_active_jobs(manager.active.borrow().len() as i32);
    show(app, state);
    let weak = app.as_weak();
    let state = state.clone();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let result = app_lib::pc_activity::Job::run(
            format!("pc-job:{job}"),
            "pc_job",
            name(&job),
            None,
            |_| {
                writer
                    .inner
                    .pc_auto_job(&job, &settings, &local, server, &active)
            },
        );
        let _ = tx.send(result);
    });
    slint::spawn_local(async move {
        let outcome = rx
            .await
            .unwrap_or_else(|_| Err("작업 중단".into()))
            .unwrap_or_else(|e| e);
        state.jobs.active.borrow_mut().remove(&id);
        state
            .jobs
            .note
            .replace(format!("{} · {outcome}", name(&id)));
        if let Some(app) = weak.upgrade() {
            let ui = app.global::<PcTools>();
            ui.set_active_jobs(state.jobs.active.borrow().len() as i32);
            if id == "trash" {
                app.invoke_request_counts();
                app.set_pending_refresh(true);
            }
            if ui.get_page() == "jobs" {
                show(&app, &state);
                refresh(&app, &state, true);
            }
        }
    })
    .unwrap();
}

pub(super) fn select(app: &Trial, state: &Rc<Session>, id: &str, retry: bool) {
    let ui = app.global::<PcTools>();
    ui.set_page("jobs".into());
    state.jobs.detail.replace(id.to_owned());
    state.jobs.retry.replace(retry.then(|| id.to_owned()));
    state.jobs.note.borrow_mut().clear();
    present(app, "자동 작업 관리", "기록 확인 중", vec![]);
    refresh(app, state, true);
}
