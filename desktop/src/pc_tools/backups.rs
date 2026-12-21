use super::*;
use crate::asset_actions::editing::editor;
use app_lib::library::MemoEditor;
use serde_json::{Value, json};

fn when(file: &Value) -> String {
    let date = file["createdAt"].as_str().unwrap_or_default();
    chrono::DateTime::parse_from_rfc3339(date)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y.%m.%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| date.into())
}
fn display(app: &Trial, data: &Value, message: &str) {
    let blocked = data["blocked"] != false;
    let server = data["server"]
        .as_str()
        .filter(|s| !s.is_empty() && app.get_server_ready());
    let mut rows = vec![row(
        "이 PC에 백업",
        "현재 관리 정보와 설정을 백업합니다. 원본 미디어는 포함되지 않습니다.",
        "local-save",
        "지금 백업",
    )];
    if let Some(address) = server {
        rows.push(row("서버 복원 지점", address, "server-ask", "서버에 백업"));
        rows.push(ToolRow {
            disabled: blocked,
            ..row(
                "서버에서 복원",
                "최신 복원 지점의 관리 정보와 원본 미디어",
                "server-restore",
                "복원 검토",
            )
        });
    } else {
        rows.push(row(
            "서버 백업과 복원",
            "연결 설정에서 서버 주소와 연결 키 확인 필요",
            "",
            "",
        ));
    }
    for (i, file) in data["files"].as_array().into_iter().flatten().enumerate() {
        let kind = match file["kind"].as_str() {
            Some("pre_restore") => "복원 전 보존",
            Some("pre_migration") => "업데이트 전 보존",
            _ => "일일 백업",
        };
        let bytes = file["byteSize"].as_f64().unwrap_or_default() / 1048576.;
        rows.push(ToolRow {
            disabled: blocked,
            ..row(
                when(file),
                format!("{kind} · {bytes:.1} MiB"),
                &format!("file:{i}"),
                "이 시점으로 복원",
            )
        });
    }
    let reason = if blocked {
        "서버 관리 데이터가 있어 전체 복원 불가"
    } else {
        "복원 전 현재 상태를 자동으로 백업합니다."
    };
    let status = if message.is_empty() {
        reason.into()
    } else {
        format!("{message}\n{reason}")
    };
    present(app, "백업과 복원", &status, rows);
}

fn refresh(app: &Trial, state: &Rc<Session>, save: Option<bool>) {
    let root = state.root.clone();
    let active = (state.writer)();
    let server = app.get_server_ready();
    let state = state.clone();
    let expected = state.backups.borrow().clone();
    if save.is_none() {
        present(app, "백업과 복원", "목록 확인 중", Vec::new());
    }
    run(
        app,
        if save.is_some() {
            "백업 중"
        } else {
            "복원 지점 확인 중"
        },
        move |_| {
            let writer = editor(Some(root), active)?;
            let message = if let Some(cloud) = save {
                let address = if cloud {
                    Some(
                        expected["server"]
                            .as_str()
                            .filter(|_| server)
                            .ok_or("서버 설정 확인 필요")?,
                    )
                } else {
                    None
                };
                app_lib::pc_activity::Job::run(
                    "pc-backup",
                    "pc_backup",
                    if cloud {
                        "서버 백업"
                    } else {
                        "로컬 백업"
                    },
                    None,
                    |_| {
                        writer.inner.pc_save_backup(
                            expected["library"].as_str().ok_or("다시 열기 필요")?,
                            address,
                        )
                    },
                )?
            } else {
                String::new()
            };
            Ok((writer.inner.pc_backups(server)?, message))
        },
        move |app, (data, note)| {
            display(app, &data, &note);
            state.backups.replace(data);
        },
    );
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, op: &str) {
    if op == "load" {
        refresh(app, state, None);
        return;
    }
    let data = state.backups.borrow();
    let server = data["server"]
        .as_str()
        .filter(|s| !s.is_empty() && app.get_server_ready());
    match op{
   "local-save"=>refresh(app,state,Some(false)),
   "server-ask" if server.is_some()=>ask(app,"server-save",&format!("저장된 서버에 관리 정보를 게시해 최신 복원 지점을 갱신합니다.\n{}",server.unwrap()),"서버에 백업"),
   "server-save" if server.is_some()=>refresh(app,state,Some(true)),
   _ if data["blocked"]!=false=>{},
   "server-restore" if server.is_some()=>ask(app,"apply-server",&format!("{}의 최신 백업으로 현재 DB를 교체하고 미디어를 복구합니다. 현재 상태를 로컬에 보존한 뒤 다시 시작합니다.",server.unwrap()),"서버에서 복원"),
   "apply-server" if server.is_some()=>switch::reopen(app,state.root.clone(),json!({"kind":"server","server":server,"library":data["library"]})),
   _=>{
      let Some((verb,index))=op.split_once(':')else{return};
      let Some(file)=index.parse::<usize>().ok().and_then(|n|data["files"].get(n))else{return};
      match verb{
        "file"=>ask(app,&format!("restore:{index}"),&format!("{}의 관리 정보로 현재 DB를 교체합니다. 미디어 파일은 변경하지 않습니다. 현재 상태를 백업한 뒤 앱을 다시 시작합니다.",when(file)),"이 시점으로 복원"),
        "restore"=>switch::reopen(app,state.root.clone(),json!({"kind":"local","file":file,"library":data["library"]})),
        _=>{}
      }
   }
 }
}

slint::slint! {
 #[edition = "1.19"]
 export component RecoveryWindow inherits Window {
    title:"Lakomics"; width: 460px; height: 162px; background:#1d1d20;
    Text {x:24px; y:24px; height:38px; color:#f5f5f7; font-size:18px; font-weight:600; text:"라이브러리 복원 중"; vertical-alignment:center;}
    Text {x:24px; y:64px; width:parent.width - 48px; height:70px; wrap:word-wrap; color:#d6d6dc;
        text:"현재 상태를 보존하고 선택한 백업을 확인합니다. 복원이 끝나면 라이브러리를 다시 엽니다.";}
 }
}

// The gallery and its connection pool must not open until the exclusive
// recovery worker has left. The new gallery waits for this process as well.
pub(super) fn recover(root: PathBuf, request: Value, args: Vec<std::ffi::OsString>) {
    let Ok(window) = RecoveryWindow::new() else {
        return;
    };
    window
        .window()
        .on_close_requested(|| slint::CloseRequestResponse::KeepWindowShown);
    let target = root.clone();
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(MemoEditor::pc_recover(&target, &request));
    });
    let weak = window.as_weak();
    slint::spawn_local(async move {
        let result = rx
            .await
            .unwrap_or(Err("복원 중단 · 라이브러리 상태 확인 필요"));
        let (message, level) = match result {
            Ok(text) => (text, rfd::MessageLevel::Info),
            Err(reason) => (reason.to_string(), rfd::MessageLevel::Error),
        };
        rfd::MessageDialog::new()
            .set_title("Lakomics")
            .set_description(message)
            .set_level(level)
            .show();
        if switch::spawn(args, &root, &json!({"kind":"reopen"})).is_none() {
            rfd::MessageDialog::new()
                .set_title("Lakomics")
                .set_description("새 창 시작 실패 · 바로가기로 다시 실행하십시오.")
                .show();
        }
        if let Some(window) = weak.upgrade() {
            let _ = window.hide();
        }
    })
    .unwrap();
    let _ = window.run();
}
