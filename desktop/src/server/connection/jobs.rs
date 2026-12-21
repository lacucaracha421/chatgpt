//! Manual publication is separate from the due-work scheduler.
use super::{Connection, Editor, Trial};
use app_lib::library::MemoEditor;
use slint::{ComponentHandle, Timer, TimerMode};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
    rc::Rc,
};

fn progress(phase: &str, done: u64, total: Option<u64>, unit: &str) -> String {
    let name = match phase {
        "connecting" => "연결 중",
        "preparing" => "자료 준비 중",
        "uploading" => "전송 중",
        "publishing" => "서버 반영 중",
        _ => "처리 중",
    };
    if let Some(total) = total.filter(|&n| n > 0) {
        if unit == "bytes" {
            return format!(
                "{name} · {:.1} / {:.1} MiB",
                done as f64 / 1048576.,
                total as f64 / 1048576.
            );
        }
        return format!("{name} · {done} / {total}");
    }
    if done > 0 {
        format!("{name} · {done}건")
    } else {
        name.into()
    }
}

fn open_report(path: &std::path::Path) -> Result<(), String> {
    let file = MemoEditor::pc_checked_report(path)?;
    let path = file.to_str().ok_or("보고서 경로 확인 필요")?;
    crate::archive::launch(path.strip_prefix(r"\\?\").unwrap_or(path), false)
}

pub(super) fn bind(app: &Trial, editor: Option<Arc<Editor>>) {
    let weak = app.as_weak();
    let report = Rc::new(RefCell::new(None::<PathBuf>));
    app.global::<Connection>().on_job(move |action| {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let ui = app.global::<Connection>();
        if app.get_private_mode()
            || !app.get_settings_open()
            || !app.get_server_ready()
            || !ui.get_ready()
            || ui.get_page() != 3
            || ui.get_saved().is_empty()
        {
            return;
        }
        let server = ui.get_saved().to_string();
        if action == "open" {
            if ui.get_report_server() == server.as_str() {
                if let Some(path) = report.borrow().as_ref() {
                    if let Err(e) = open_report(path) {
                        ui.set_notice(e.into());
                    }
                }
            }
            return;
        }
        if ui.get_held() {
            ui.set_notice("이 PC의 송신 보류 중".into());
            return;
        }
        let op = match action.as_str() {
            "verify" if ui.get_has_api() && ui.get_has_publisher() => "verify",
            "characters" if ui.get_has_api() => "characters",
            "catalog" if ui.get_has_publisher() => "catalog",
            _ => {
                ui.set_notice("게시 대상과 서버 키 확인 필요".into());
                return;
            }
        };
        if op == "verify" {
            ui.set_report_server(Default::default());
            report.replace(None);
        }
        ui.set_running(true);
        ui.set_notice(Default::default());
        ui.set_job_server(server.as_str().into());
        ui.set_job_note("시작 중".into());
        let (tx, rx) = futures_channel::oneshot::channel();
        let editor = editor.clone();
        let latest = Arc::new(Mutex::new(None::<String>));
        let status = latest.clone();
        std::thread::spawn(move || {
            let result = if let Some(editor) = editor {
                editor
                    .inner
                    .pc_cloud_job(op, &server, |phase, n, total, unit| {
                        if let Ok(mut slot) = status.lock() {
                            *slot = Some(progress(phase, n, total, unit));
                        }
                    })
            } else {
                // Only the generated gallery binds a service without an editor.
                if let Ok(mut slot) = status.lock() {
                    *slot = Some(progress("preparing", 3, Some(5), "items"));
                }
                std::thread::sleep(Duration::from_millis(300));
                Ok((
                    match op {
                        "characters" => "모바일 캐릭터 게시 완료 · 보기 5개",
                        "catalog" => "카탈로그 게시 완료 · 작품 10개",
                        _ => "컬렉션 점검 완료 · 누락 없음",
                    }
                    .into(),
                    None,
                ))
            };
            let _ = tx.send(result);
        });
        // Coalesce upload callbacks so large catalogs cannot saturate the UI thread.
        let weak = app.as_weak();
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
            if let Some(app) = weak.upgrade() {
                if let Some(note) = latest.lock().ok().and_then(|mut slot| slot.take()) {
                    app.global::<Connection>().set_job_note(note.into());
                }
            }
        });
        let weak = app.as_weak();
        let report = report.clone();
        slint::spawn_local(async move {
            let result = rx.await;
            timer.stop();
            let Some(app) = weak.upgrade() else {
                return;
            };
            let ui = app.global::<Connection>();
            ui.set_running(false);
            match result {
                Ok(Ok((message, file))) => {
                    ui.set_job_note(message.into());
                    if let Some(file) = file {
                        report.replace(Some(file));
                        ui.set_report_server(ui.get_job_server());
                    }
                }
                Ok(Err(reason)) => ui.set_job_note(reason.into()),
                Err(_) => ui.set_job_note("서버 작업 중단".into()),
            }
        })
        .unwrap();
    });
}
