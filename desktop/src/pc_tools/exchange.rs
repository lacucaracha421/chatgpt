use super::*;
use slint::Model;
use app_lib::pc_exchange::{self as api, DirectReceive, OpenOutcome};

#[cfg(windows)]
fn downloads() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::Win32::{
        System::Com::CoTaskMemFree,
        UI::Shell::{SHGetKnownFolderPath, FOLDERID_Downloads, KF_FLAG_DEFAULT},
    };
    // Respect redirected Downloads. The shell allocates a NUL-terminated path
    // with the COM task allocator, even when the app is installed elsewhere.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let path = OsString::from_wide(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        Some(path.into())
    }
}
#[cfg(not(windows))]
fn downloads() -> Option<PathBuf> {
    None
}

pub(crate) fn start(owner: Arc<Editor>) {
    let Some(config) = crate::library::comics::machine_file()
        .and_then(|path| path.parent())
        .map(PathBuf::from)
    else {
        return;
    };
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return;
    };
    std::thread::spawn(move || {
        if let Some(dir) = downloads() {
            owner
                .inner
                .pc_start_exchange(config, local.join("com.lakomics.desktop"), dir);
        }
    });
}

fn availability(state: &str) -> &'static str {
    match state {
        "ready" => "연결됨",
        "offline" => "서버 응답 대기",
        "held" => "서버 보내기 보류 중",
        "starting" => "연결 확인 중",
        _ => "연결 설정 필요",
    }
}
pub(crate) fn show_settings(app: &Trial, data: api::Settings, note: &str) {
    let ui = app.global::<PcTools>();
    if ui.get_page() != "exchange-settings" || app.get_private_mode() {
        return;
    }
    ui.set_masked(true);
    ui.set_input_label("전송 전용 키".into());
    ui.set_input_action("save".into());
    ui.set_input_button(
        if data.configured {
            "키 교체"
        } else {
            "키 저장"
        }
        .into(),
    );
    let direct = match data.direct {
        DirectReceive::Allowed => "개인 네트워크 허용됨",
        DirectReceive::Blocked => "방화벽 허용 필요",
        DirectReceive::Public => "공용 네트워크 · 개인 네트워크에 연결 필요",
        DirectReceive::Unsupported => "직접 수신 시작 실패 · 서버 경유",
        DirectReceive::Unknown => "방화벽 상태 확인 필요",
    };
    let mut rows = vec![
        row(
            format!("전송 서버 · {}", availability(data.state)),
            data.message
                .as_deref()
                .unwrap_or("직접 연결이 어려우면 서버를 경유해 전송"),
            "refresh",
            "새로고침",
        ),
        row(
            if data.configured {
                "전용 키 사용 중"
            } else {
                "전용 키 등록·확인"
            },
            "Windows 자격 증명에 저장 · 라이브러리 동기화 키와 별도",
            "remove",
            "키 삭제",
        ),
        ToolRow {
            disabled: !matches!(data.direct, DirectReceive::Blocked | DirectReceive::Unknown),
            ..row(
                format!("직접 수신 · {direct}"),
                "이 앱에만 적용 · Windows 관리자 승인 필요",
                "allow",
                "개인 네트워크 수신 허용",
            )
        },
    ];
    rows.push(row(
        "받은 파일 자동 저장",
        "다운로드 폴더의 Lakomics 하위 폴더에 저장",
        "",
        "",
    ));
    present(
        app,
        "파일 전송 설정",
        if note.is_empty() {
            "전송 전용 키는 저장 후 표시되지 않음"
        } else {
            note
        },
        rows,
    );
}

pub(super) fn settings(app: &Trial, op: &str) {
    let ui = app.global::<PcTools>();
    if !app.get_server_ready() {
        present(
            app,
            "파일 전송 설정",
            "서버 동기화 옵션으로 실행 필요",
            vec![],
        );
        return;
    }
    let op = match op {
        "save" if ui.get_value().trim().is_empty() => {
            ui.set_status("전송 전용 키 입력 필요".into());
            return;
        }
        "save" if api::can_register_key() => "confirm-save",
        "save" => return ask(app, "confirm-save", "기존 전송 키가 있으면 교체합니다. 대기 중인 전송에도 새 키를 사용합니다.", "전송 키 저장"),
        "remove" => return ask(app, "confirm-remove", "이 PC에서 전송 전용 키를 삭제합니다. 다시 등록할 때까지 기기 간 파일 전송이 중단됩니다.", "전송 키 삭제"),
        "load" | "refresh" | "confirm-save" | "confirm-remove" | "allow" => op,
        _ => return,
    };
    let key = (op == "confirm-save").then(|| ui.get_value().to_string());
    ui.set_value(Default::default());
    if op == "load" {
        present(app, "파일 전송 설정", "전송 서비스 확인 중", vec![]);
    }
    let op = op.to_owned();
    run(
        app,
        "연결 상태 확인 중",
        move |_| {
            let mut direct = None;
            let note = match op.as_str() {
                "confirm-save" => {
                    api::update_key(key)?;
                    "전송 전용 키 저장 완료 · 연결 확인 중"
                }
                "confirm-remove" => {
                    api::update_key(None)?;
                    "전송 전용 키 삭제 완료"
                }
                "allow" => {
                    let result = api::allow_private_network()?;
                    direct = Some(result.state);
                    match result.outcome {
                        OpenOutcome::Opened => "방화벽 허용 요청 완료",
                        OpenOutcome::Cancelled => "방화벽 변경 취소",
                        OpenOutcome::Failed => "방화벽 변경 실패 · 관리자 권한 확인 필요",
                    }
                }
                "refresh" => {
                    api::refresh()?;
                    "서버 상태 갱신 요청 완료"
                }
                _ => "",
            };
            let data = api::settings(direct)?;
            Ok((data, note))
        },
        |app, (data, note)| show_settings(app, data, note),
    );
}

mod history;
use std::cell::Cell;
#[derive(Default)]
pub(super) struct Manager {
    timer: Timer,
    revision: Cell<u64>,
    loading: Cell<bool>,
    files: RefCell<Vec<PathBuf>>,
    note: RefCell<String>,
}

fn active_page(app: &Trial) -> bool {
    let ui = app.global::<PcTools>();
    app.get_settings_open()
        && ui.get_page() == "exchange"
        && !app.get_private_mode()
        && !app.get_safe_only()
}

pub(crate) fn render(app: &Trial, data: api::Snapshot, note: &str) {
    if !active_page(app) {
        return;
    }
    let ui = app.global::<PcTools>();
    let selection = ui.get_peer();
    let target = data
        .devices
        .iter()
        .find(|d| d.device_id == selection.as_str())
        .or_else(|| {
            if selection.is_empty() {
                data.devices.first()
            } else {
                None
            }
        });
    let peer = target.map_or("", |d| d.name.as_str());
    let ready = target.is_some() && data.availability.state == "ready";
    ui.set_can_send(ready);
    ui.set_peer_name(peer.into());
    if let Some(d) = target {
        ui.set_peer(d.device_id.as_str().into());
    }
    let mut rows = vec![ToolRow {
        disabled: !ready,
        alternate: if ready {
            "folders".into()
        } else {
            Default::default()
        },
        secondary: "폴더 선택".into(),
        ..row(
            if ready {
                format!("{peer}에 보내기")
            } else if target.is_some() {
                "전송 서버 연결 필요".into()
            } else {
                "받을 기기 선택 필요".into()
            },
            "파일·폴더를 여기에 놓기 · 폴더는 ZIP 압축 · 파일당 최대 2GB",
            "files",
            "파일 선택",
        )
    }];
    for d in &data.devices {
        if target.is_some_and(|p| p.device_id == d.device_id) {
            continue;
        }
        let kind = match d.kind.as_str() {
            "pc" => "PC",
            "phone" => "휴대폰",
            _ => "태블릿",
        };
        rows.push(row(
            d.name.as_str(),
            kind,
            &format!("device:{}", d.device_id),
            "기기 선택",
        ));
    }
    if data.devices.is_empty() {
        rows.push(row(
            "연결된 기기 없음",
            "상대 기기의 Lakomics에서 전송 화면 열기",
            "",
            "",
        ));
    }
    let inbox = ui.get_inbox_only();
    rows.push(ToolRow {
        alternate: "folder".into(),
        secondary: "저장 폴더".into(),
        ..row(
            if inbox {
                "받은 파일"
            } else {
                "전송 기록"
            },
            data.folder.as_deref().unwrap_or("다운로드 폴더 확인 필요"),
            "filter",
            if inbox {
                "전체 보기"
            } else {
                "받은 파일만"
            },
        )
    });
    rows.extend(history::rows(&data, target, inbox));
    let status = format!(
        "{} · {}{}\n{}",
        data.self_name.as_deref().unwrap_or("이 PC"),
        availability(data.availability.state),
        target.map(|d| format!(" · {}", d.name)).unwrap_or_default(),
        if !note.is_empty() {
            note
        } else {
            data.availability
                .message
                .as_deref()
                .unwrap_or("받은 파일은 다운로드 폴더에 자동 저장")
        }
    );
    present(app, "보내기와 받기", &status, rows);
}

fn refresh(app: &Trial, state: &Rc<Session>, force: bool) {
    let ui = app.global::<PcTools>();
    if !active_page(app) || ui.get_busy() || !ui.get_pending().is_empty() {
        return;
    }
    let rev = api::revision();
    let m = &state.exchange;
    if !force && m.revision.get() == rev {
        return;
    }
    if m.loading.replace(true) {
        if force {
            m.revision.set(u64::MAX);
        }
        return;
    }
    m.revision.set(rev);
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(api::view(true));
    });
    let weak = app.as_weak();
    let session = Rc::downgrade(state);
    slint::spawn_local(async move {
        let result = rx
            .await
            .unwrap_or_else(|_| Err("전송 기록 확인 실패".into()));
        let Some(state) = session.upgrade() else {
            return;
        };
        let m = &state.exchange;
        m.loading.set(false);
        let Some(app) = weak.upgrade().filter(active_page) else {
            return;
        };
        let ui = app.global::<PcTools>();
        if ui.get_busy() || !ui.get_pending().is_empty() {
            m.revision.set(u64::MAX);
            return;
        }
        match result {
            Ok(view) => render(&app, view, &m.note.borrow()),
            Err(message) => present(
                &app,
                "보내기와 받기",
                &message,
                vec![row(
                    "전송 서비스 확인",
                    "다운로드 경로와 서버 설정 확인",
                    "reload",
                    "다시 확인",
                )],
            ),
        }
    })
    .unwrap();
}

pub(super) fn attach(app: &Trial, state: &Rc<Session>) {
    let weak = app.as_weak();
    let session = Rc::downgrade(state);
    state
        .exchange
        .timer
        .start(TimerMode::Repeated, Duration::from_millis(500), move || {
            let (Some(app), Some(state)) = (weak.upgrade(), session.upgrade()) else {
                return;
            };
            let ui = app.global::<PcTools>();
            let unseen = api::unread() as i32;
            if ui.get_unread() != unseen {
                ui.set_unread(unseen);
            }
            if active_page(&app) {
                if app.get_server_ready() {
                    refresh(&app, &state, false);
                }
            } else {
                state.exchange.files.borrow_mut().clear();
            }
        });
}

fn prepare(app: &Trial, state: &Session, paths: Vec<PathBuf>) {
    let ui = app.global::<PcTools>();
    if paths.is_empty() || !ui.get_can_send() {
        return;
    }
    let mut files = state.exchange.files.borrow_mut();
    if ui.get_pending() != "send" {
        files.clear();
    }
    files.extend(paths);
    let mut lines = Vec::with_capacity(files.len());
    let mut folders = false;
    for path in files.iter() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let detail = match path.metadata() {
            Ok(m) if m.is_dir() => {
                folders = true;
                "폴더".to_owned()
            }
            Ok(m) => history::size(m.len()),
            Err(_) => "크기 확인 불가".to_owned(),
        };
        lines.push(format!("{name}   ·   {detail}"));
    }
    let zip = if folders { "   ·   폴더는 ZIP으로 압축" } else { "" };
    ask(
        app,
        "send",
        &format!("{}개 항목{zip}\n\n{}", files.len(), lines.join("\n")),
        &format!("{}개 전송", files.len()),
    );
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, op: &str) {
    if !active_page(app) {
        return;
    }
    let ui = app.global::<PcTools>();
    let m = &state.exchange;
    if op == "load" {
        ui.set_can_send(false);
        m.files.borrow_mut().clear();
        m.note.borrow_mut().clear();
        if !app.get_server_ready() {
            present(
                app,
                "보내기와 받기",
                "서버 동기화 옵션으로 실행 필요",
                vec![],
            );
            return;
        }
        present(app, "보내기와 받기", "기기와 전송 기록 확인 중", vec![]);
        let _ = api::refresh();
        refresh(app, state, true);
        return;
    }
    if !app.get_server_ready() {
        ui.set_status("서버 동기화 옵션으로 실행 필요".into());
        return;
    }
    if let Some(path) = op.strip_prefix("drop:") {
        if ui.get_pending().is_empty() || ui.get_pending() == "send" {
            prepare(app, state, vec![PathBuf::from(path)]);
        }
        return;
    }
    if !ui.get_pending().is_empty() {
        return;
    }
    if let Some(id) = op.strip_prefix("device:") {
        ui.set_peer(id.into());
        ui.set_can_send(false);
        m.note.borrow_mut().clear();
        refresh(app, state, true);
        return;
    }
    match op {
        "settings" => {
            ui.set_exchange_return(true);
            ui.set_page("exchange-settings".into());
            settings(app, "load");
            return;
        }
        "files" | "folders" if ui.get_can_send() => {
            let folders = op == "folders";
            let state = state.clone();
            run(
                app,
                "보낼 항목 선택 중",
                move |_| {
                    let dialog = rfd::FileDialog::new();
                    Ok(if folders {
                        dialog.pick_folders()
                    } else {
                        dialog.pick_files()
                    }
                    .unwrap_or_default())
                },
                move |app, paths| {
                    if active_page(app) {
                        refresh(app, &state, true);
                        prepare(app, &state, paths);
                    }
                },
            );
            return;
        }
        "filter" => {
            ui.set_inbox_only(!ui.get_inbox_only());
            refresh(app, state, true);
            return;
        }
        "reload" => {
            m.note.borrow_mut().clear();
            let _ = api::refresh();
            refresh(app, state, true);
            return;
        }
        _ => {}
    }
    let (verb, id) = op.split_once(':').unwrap_or((op, ""));
    match verb {
        "clear" | "open" => {
            let (question,button)=match verb{
                "open"=>("보낸 기기와 파일을 확인한 뒤 기본 프로그램으로 여십시오.","파일 열기"),
                _=>("실패한 전송 기록을 지웁니다. 원본은 유지됩니다.","기록 지우기")
            };
            let context = ui.get_rows().iter()
                .find(|r| r.action == op || r.alternate == op)
                .map(|r| format!("{}\n{}\n\n", r.label, r.detail))
                .unwrap_or_default();
            ask(app, &format!("confirm:{op}"), &format!("{context}{question}"), button);
            return;
        }
        "send" if !ui.get_can_send() => return,
        "send" | "confirm" | "retry" | "folder" | "reveal" | "cancel" | "decline" => {}
        _ => return,
    }
    let paths = m.files.take();
    let target = ui.get_peer().to_string();
    let op = if verb == "confirm" { id } else { op }.to_owned();
    let state = state.clone();
    run(
        app,
        "전송 상태 확인 중",
        move |_| {
            let (verb, id) = op.split_once(':').unwrap_or((&op, ""));
            match verb {
                "send" if !paths.is_empty() => {
                    let total = paths.len();
                    let count = api::send(paths, target)?;
                    Ok(if total == count {
                        format!("{count}개 보내기 대기열 등록")
                    } else {
                        format!("{total}개 중 {count}개 등록 · 파일 크기와 경로 확인 필요")
                    })
                }
                "open" | "reveal" | "folder" => {
                    let path = if verb == "folder" {
                        api::folder()?
                    } else {
                        api::receipt(id)?
                    };
                    crate::archive::launch(&path.to_string_lossy(), verb == "reveal")?;
                    Ok(String::new())
                }
                _ => {
                    api::control(verb, id)?;
                    Ok("전송 기록 갱신 완료".to_owned())
                }
            }
        },
        move |app, note| {
            state.exchange.note.replace(note);
            refresh(app, &state, true);
        },
    );
}
