//! Reopen in a fresh process so readers, writer leases and worker threads
//! cannot outlive the old catalog. Only the normal close guard can hand off.
use super::*;
use app_lib::library::Library;
use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::Path,
    process::{ChildStdin, Command, Stdio},
    sync::OnceLock,
};
use serde_json::{Value, json};

thread_local! {static NEXT:RefCell<Option<(PathBuf,Value)>>=const{RefCell::new(None)};}
// The next client waits for EOF. The OS closes this handle on parent exit,
// after the last UI and background database handles have gone away.
static PIPE: OnceLock<ChildStdin> = OnceLock::new();

fn dialog(text: &str, confirm: bool) -> bool {
    let prompt = rfd::MessageDialog::new()
        .set_title("Lakomics")
        .set_description(text);
    if confirm {
        prompt.set_buttons(rfd::MessageButtons::OkCancel).show() == rfd::MessageDialogResult::Ok
    } else {
        prompt.set_level(rfd::MessageLevel::Error).show();
        false
    }
}

fn inspect(root: &Path) -> JobResult<bool> {
    let canonical = crate::library::local_root(root).map_err(|_| "이 PC의 폴더만 선택 가능")?;
    let file = canonical.join("library.sqlite");
    if !file.exists() {
        if fs::read_dir(root)
            .map_err(|_| "폴더 읽기 실패")?
            .next()
            .is_none()
        {
            return Ok(true);
        }
        return Err("라이브러리가 있는 폴더 또는 빈 폴더 선택 필요".into());
    }
    if !file.is_file() || file.canonicalize().ok().as_ref() != Some(&file) {
        return Err("라이브러리 파일 위치 확인 필요".into());
    }
    // Even a nominally read-only SQLite open may create WAL sidecars.
    let mut header = [0u8; 16];
    fs::File::open(&file)
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(|_| "라이브러리 읽기 실패")?;
    if &header != b"SQLite format 3\0" {
        return Err("라이브러리 파일 확인 필요".into());
    }
    if let Some((db, _guards)) = crate::library::account_connection(root) {
        check_schema(&db)?;
    }
    Ok(false)
}

fn check_schema(db: &rusqlite::Connection) -> JobResult<()> {
    db.prepare("SELECT a.id,s.singleton FROM assets a,library_settings s LIMIT 0")
        .map_err(|_| "Lakomics 라이브러리 확인 필요")?;
    Ok(())
}
pub(crate) fn prepare(root: &Path, new: bool, edit: bool) -> JobResult<()> {
    if inspect(root)? != new {
        return Err("선택한 폴더 변경됨 · 다시 선택 필요".into());
    }
    if new {
        if !edit {
            return Err("새 라이브러리를 만들려면 에셋 편집 권한 필요".into());
        }
        Library::create_pc_folder(root)?;
    } else if edit {
        // A confirmed application-level open may initialize the WAL pair.
        let reader = rusqlite::Connection::open_with_flags(
            root.join("library.sqlite"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(|_| "라이브러리 읽기 실패")?;
        check_schema(&reader)?;
    }
    if edit {
        Library::migrate_database(root)
            .map_err(|_| "라이브러리 준비 실패 · 사용 중인 프로그램과 백업 확인 필요")?;
    }
    let (db, _guards) = crate::library::account_connection(root)
        .ok_or("라이브러리 열기 실패 · 사용 중인 폴더와 DB 상태 확인 필요")?;
    check_schema(&db)
}

fn previous() -> Option<PathBuf> {
    let settings = fs::read(crate::window_state::view_path()?).ok()?;
    let view: Value = serde_json::from_slice(&settings).ok()?;
    let root = PathBuf::from(view["recentLibrary"].as_str()?);
    (inspect(&root) == Ok(false) && crate::library::account_connection(&root).is_some())
        .then_some(root)
}

pub(crate) fn startup(mut args: Vec<OsString>) -> Option<Vec<OsString>> {
    let offset = if args.first().is_some_and(|s| s == "--video-decoder") {
        2
    } else {
        0
    };
    if args.first().is_some_and(|s| s == "--pc-handoff") {
        args.remove(0);
        let mut bytes = Vec::new();
        if std::io::stdin()
            .take(65537)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() > 65536
        {
            return None;
        }
        let data: Value = serde_json::from_slice(&bytes).ok()?;
        let index = args.iter().position(|s| s == "--library")?;
        let root = PathBuf::from(args.get(index + 1)?);
        if root.to_str() != data["root"].as_str() || inspect(&root) != Ok(false) {
            dialog("선택한 라이브러리를 다시 확인하십시오.", false);
            return None;
        }
        let task = &data["task"];
        if !task.is_null() {
            if !args.iter().any(|arg| arg == "--edit-assets") {
                return None;
            }
            match task["kind"].as_str() {
                Some("local" | "server") => {
                    if task["kind"] == "server" && !args.iter().any(|arg| arg == "--sync-server") {
                        return None;
                    }
                    super::backups::recover(root, task.clone(), args);
                    return None;
                }
                Some("reopen") => {
                    if Library::migrate_database(&root).is_err() {
                        dialog("라이브러리 다시 열기 실패 · 복원 상태 확인 필요", false);
                        return None;
                    }
                }
                _ => return None,
            }
        }
        return Some(args);
    }
    let select = args.get(offset).is_some_and(|s| s == "--choose-library");
    if !select && args.len() != offset {
        return Some(args);
    }
    if select {
        args.remove(offset);
    }
    if !select {
        if let Some(root) = previous() {
            args.extend([OsString::from("--library"), root.into_os_string()]);
            return Some(args);
        }
    }
    loop {
        let root = rfd::FileDialog::new()
            .set_title("라이브러리 또는 새로 만들 빈 폴더 선택")
            .pick_folder()?;
        let new = match inspect(&root) {
            Ok(new) => new,
            Err(e) => {
                dialog(&e, false);
                continue;
            }
        };
        let edit = args.iter().any(|arg| arg == "--edit-assets");
        if new {
            if !dialog(
                "선택한 빈 폴더에 라이브러리를 만들고 에셋 편집을 켭니다.",
                true,
            ) {
                continue;
            }
            if !edit {
                args.push("--edit-assets".into());
            }
        }
        if let Err(reason) = prepare(&root, new, edit || new) {
            dialog(&reason, false);
            continue;
        }
        args.splice(
            offset..offset,
            [OsString::from("--library"), root.into_os_string()],
        );
        return Some(args);
    }
}

pub(super) fn handle(app: &Trial, state: &Rc<Session>, action: &str) {
    match action {
        "load" => {
            state.chosen.borrow_mut().take();
            present(app,"라이브러리 변경","편집과 실행 옵션을 유지해 새 창으로 전환합니다. 폴더를 지정한 바로가기는 다음에도 지정한 폴더를 엽니다.",vec![row("현재 라이브러리",state.root.to_string_lossy().as_ref(),"choose","폴더 선택")]);
        }
        "choose" => {
            let state = state.clone();
            run(
                app,
                "폴더 선택 중",
                move |_| {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("라이브러리 폴더 선택")
                        .pick_folder()
                    else {
                        return Ok(None);
                    };
                    let new = inspect(&path)?;
                    Ok(Some((path, new)))
                },
                move |app, selected| {
                    handle(app, &state, "load");
                    if let Some((path, new)) = selected {
                        if app.get_private_mode() || app.global::<PcTools>().get_page() != "library"
                        {
                            return;
                        }
                        select(app, &state, path, new);
                    }
                },
            );
        }
        "open" | "create" => {
            let Some(path) = state.chosen.borrow_mut().take() else {
                return;
            };
            let edit = app.get_allow_asset_edit();
            let action_is_new = action == "create";
            run(
                app,
                "라이브러리 준비 중",
                move |_| {
                    prepare(&path, action_is_new, edit)?;
                    Ok(path)
                },
                move |app, path| {
                    if app.global::<PcTools>().get_page() == "library" && !app.get_private_mode() {
                        reopen(app, path, Value::Null);
                    }
                },
            );
        }
        _ => {}
    }
}

fn select(app: &Trial, state: &Rc<Session>, path: PathBuf, new: bool) {
    let ui = app.global::<PcTools>();
    if path.canonicalize().ok() == state.root.canonicalize().ok() {
        ui.set_status("이미 사용 중인 라이브러리".into());
        return;
    }
    if new && !app.get_allow_asset_edit() {
        ui.set_status("새 라이브러리는 에셋 편집이 가능한 창에서 생성 가능".into());
        return;
    }
    let info = if new {
        "빈 폴더에 새 라이브러리를 만듭니다."
    } else if app.get_allow_asset_edit() {
        "필요한 경우 백업 후 라이브러리를 업데이트합니다."
    } else {
        "읽기 전용으로 엽니다."
    };
    let sync = if app.get_server_enabled() {
        " 새 라이브러리의 동기화 설정이 적용됩니다."
    } else {
        ""
    };
    ask(
        app,
        if new { "create" } else { "open" },
        &format!(
            "{}\n{info}{sync}\n현재 창을 닫고 전환합니다.",
            path.display()
        ),
        if new {
            "만들고 전환"
        } else {
            "라이브러리 전환"
        },
    );
    state.chosen.replace(Some(path));
}

pub(super) fn reopen(app: &Trial, path: PathBuf, task: Value) {
    NEXT.with(|next| next.replace(Some((path, task))));
    app.window()
        .dispatch_event(slint::platform::WindowEvent::CloseRequested);
    if NEXT.with(|next| next.take().is_some()) {
        app.global::<PcTools>()
            .set_status("진행 중인 작업을 마친 뒤 다시 시도하십시오.".into());
    }
}

pub(crate) fn arguments(mut args: Vec<OsString>, root: &Path) -> Option<Vec<OsString>> {
    let i = args
        .iter()
        .position(|arg| arg == "--library" || arg == "--choose-library")
        .unwrap_or(args.len());
    if args.get(i).is_some_and(|s| s == "--library") {
        *args.get_mut(i + 1)? = root.as_os_str().to_owned();
    } else {
        if i < args.len() {
            args.remove(i);
        }
        args.splice(
            i..i,
            [OsString::from("--library"), root.as_os_str().to_owned()],
        );
    }
    Some(args)
}
fn launch(app: &Trial, root: &Path, task: &Value) -> Option<()> {
    if PIPE.get().is_some() {
        return None;
    }
    let mut args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.first().is_some_and(|s| s == "--pc-handoff") {
        args.remove(0);
    }
    let mut args = arguments(args, root)?;
    if app.get_allow_asset_edit() && !args.iter().any(|v| v == "--edit-assets") {
        args.push("--edit-assets".into());
    }
    spawn(args, root, task)
}
pub(super) fn spawn(args: Vec<OsString>, root: &Path, task: &Value) -> Option<()> {
    let payload = serde_json::to_vec(&json!({"root":root.to_str()?,"task":task})).ok()?;
    if payload.len() > 65536 {
        return None;
    }
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg("--pc-handoff")
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
        .ok()?;
    let mut pipe = child.stdin.take()?;
    pipe.write_all(&payload).ok()?;
    PIPE.set(pipe).ok()
}
pub(crate) fn switching() -> bool {
    NEXT.with(|next| next.borrow().is_some())
}
pub(crate) fn complete(app: &Trial) -> bool {
    let Some((root, task)) = NEXT.with(|next| next.take()) else {
        return true;
    };
    if launch(app, &root, &task).is_some() {
        true
    } else {
        app.global::<PcTools>()
            .set_status("새 창 시작 실패 · 현재 창 유지".into());
        false
    }
}
