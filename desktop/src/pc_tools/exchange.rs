use super::*;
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
                "이 PC의 개인 네트워크에서만 직접 받기 허용",
                "allow",
                "방화벽 허용",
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
    match op{
        "save" if ui.get_value().trim().is_empty()=>{ui.set_status("전송 전용 키 입력 필요".into());return;}
        "save"=>return ask(app,"confirm-save","전송 전용 키를 저장합니다. 기존 키가 있으면 교체되며 대기 중인 전송에 새 키를 사용합니다.","저장"),
        "remove"=>return ask(app,"confirm-remove","이 PC에서 전송 전용 키를 삭제합니다. 다시 등록할 때까지 기기 간 파일 전송이 중단됩니다.","키 삭제"),
        "allow"=>return ask(app,"confirm-allow","Windows 방화벽에서 현재 앱의 개인 네트워크 직접 수신을 허용합니다. 관리자 권한 확인 창이 열립니다.","허용"),
        "load"|"refresh"|"confirm-save"|"confirm-remove"|"confirm-allow"=>{}
        _=>return,
    }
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
                "confirm-allow" => {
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
