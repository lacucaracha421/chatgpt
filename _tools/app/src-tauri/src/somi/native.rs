//! The Slint process and the original Kone webview need separate main loops.
//! A private pair of inherited pipes carries typed operations and image bytes.
//! No browser state or signed page addresses leave the Tauri process.
use super::{thumbs, KoneTransport, SomiState, LOGIN};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::Mutex,
    thread,
    time::Duration,
};
use tauri::{AppHandle, Manager};

/// Only reconcile an existing signed-in profile. No webview, post read or index rebuild.
pub(crate) fn sync_saved(
    db: rusqlite::Connection,
    endpoint: &str,
    remote: &impl super::shared::Remote,
) -> Result<Option<bool>, String> {
    let index = super::SomiIndex { db };
    if index.profile()?.is_none() {
        return Ok(None);
    }
    let before = index.shared_cursor(endpoint)?;
    let index = Mutex::new(index);
    if !super::shared::reconcile(&index, endpoint, remote)? {
        return Err("SOMI_UNAVAILABLE".into());
    }
    let after = super::locked(&index)?.shared_cursor(endpoint)?;
    Ok(Some(after != before))
}

#[derive(Deserialize, Serialize)]
pub enum SomiCommand {
    Login,
    Logout,
    Refresh(bool),
    Status,
    Warm,
    PreparedPage { id: String, number: u32 },
    Page { id: String, number: Option<u32> },
    Remember { id: String, number: u32 },
    Bookmark(String),
    Covers(Vec<String>),
}

#[derive(Default, Deserialize, Serialize)]
pub struct SomiReply {
    pub head_changed: bool,
    pub number: u32,
    pub total: u32,
    pub marked: bool,
    pub syncing: bool,
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

async fn handle(app: &AppHandle, cmd: SomiCommand) -> Result<SomiReply, String> {
    let state = app.state::<SomiState>();
    let mut result = SomiReply::default();
    if matches!(cmd, SomiCommand::Logout) {
        state.logout(app).await?;
        return Ok(result);
    }
    if matches!(cmd, SomiCommand::Login) {
        state.login(app).await?;
        while app.get_webview_window("kone-login").is_some() {
            thread::sleep(Duration::from_millis(250));
        }
        state.recheck_login();
    }
    let current = state.status(app, false).await?;
    if !current.logged_in {
        return Err(LOGIN.into());
    }
    match cmd {
        SomiCommand::Login | SomiCommand::Refresh(_) => {
            state.sync_now(app, matches!(cmd, SomiCommand::Refresh(true)))?;
            result.syncing = true;
        }
        SomiCommand::Warm => {
            app.state::<KoneTransport>()
                .warm(app, state.require_login()?);
        }
        SomiCommand::Status => {
            result.syncing = current.syncing;
            if !current.syncing && current.sync_error.is_some() {
                return Err("SOMI_SYNC_FAILED".into());
            }
        }
        SomiCommand::Bookmark(id) => result.marked = state.toggle_bookmark(app, &id)?,
        SomiCommand::Remember { id, number } => state.save_page(app, &id, number)?,
        SomiCommand::Covers(ids) => {
            let head = || -> Result<_, String> {
                Ok(super::locked(state.index(app)?)?.place_at(0)?.map(|c| c.id))
            };
            let before = head()?;
            state.fill_covers(app, ids).await?;
            result.head_changed = before != head()?;
        }
        // Lookahead must not open (or reopen) an article, increment views,
        // update the index, or advance the saved reading position.
        SomiCommand::PreparedPage { id, number } => {
            let epoch = state.require_login()?;
            let (url, total) = {
                let opened = super::locked(&state.opened)?;
                let post = opened
                    .get(&id)
                    .filter(|(at, _)| at.elapsed() < Duration::from_secs(480))
                    .and_then(|(_, post)| post.as_ref().ok())
                    .ok_or("SOMI_UNAVAILABLE")?;
                let offset = number.checked_sub(1).ok_or("SOMI_UNAVAILABLE")?;
                let url = post
                    .page_urls
                    .get(offset as usize)
                    .ok_or("SOMI_UNAVAILABLE")?;
                (url.clone(), post.page_urls.len())
            };
            result.total = total as u32;
            result.number = number;
            result.bytes = thumbs::page(&url)?;
            if !state.current(epoch) {
                return Err(LOGIN.into());
            }
        }
        SomiCommand::Page { id, number } => {
            let epoch = state.require_login()?;
            let post = state.open_post(app, &id).await?;
            result.total = post.page_urls.len() as u32;
            result.number = number.unwrap_or(post.initial_page).clamp(1, result.total);
            let page = &post.page_urls[result.number as usize - 1];
            result.bytes = thumbs::page(page)?;
            if !state.current(epoch) {
                return Err(LOGIN.into());
            }
        }
        SomiCommand::Logout => unreachable!(),
    }
    Ok(result)
}

fn serve(app: AppHandle) {
    let (send, receive) = std::sync::mpsc::channel();
    let exit = app.clone();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut input = stdin.lock();
        loop {
            let mut line = String::new();
            if !matches!(input.by_ref().take(8192).read_line(&mut line), Ok(1..))
                || !line.ends_with('\n')
            {
                break;
            }
            let Ok(cmd) = serde_json::from_str::<SomiCommand>(&line) else {
                break;
            };
            if send.send(cmd).is_err() {
                break;
            }
        }
        // This also closes an abandoned login window when the parent exits.
        exit.exit(0);
    });
    for command in receive {
        let response =
            tauri::async_runtime::block_on(handle(&app, command)).map_err(|e| match e.as_str() {
                LOGIN => LOGIN,
                "SOMI_POST_GONE" | "SOMI_NO_IMAGES" => "SOMI_POST_GONE",
                _ => "SOMI_UNAVAILABLE",
            });
        let body = response
            .as_ref()
            .map(|r| r.bytes.as_slice())
            .unwrap_or_default();
        let mut out = io::stdout().lock();
        if serde_json::to_writer(&mut out, &(&response, body.len())).is_err()
            || out.write_all(b"\n").is_err()
            || out.write_all(body).is_err()
            || out.flush().is_err()
        {
            break;
        }
    }
    app.exit(0);
}

pub fn run_somi_worker() -> Result<(), tauri::Error> {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(crate::commands::AppState::default())
        .manage(KoneTransport::default())
        .manage(SomiState::default())
        .setup(|app| {
            let handle = app.handle().clone();
            thread::spawn(move || serve(handle));
            Ok(())
        })
        .build(tauri::generate_context!())?;
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            api.prevent_exit();
        }
    });
    Ok(())
}

struct Pipes {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl Pipes {
    fn start() -> io::Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .arg("--somi-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        Ok(Self {
            child,
            input,
            output,
        })
    }

    fn request(&mut self, cmd: &SomiCommand) -> io::Result<Result<SomiReply, String>> {
        let input = self.input.as_mut().unwrap();
        serde_json::to_writer(&mut *input, cmd)?;
        input.write_all(b"\n")?;
        input.flush()?;
        let mut line = String::new();
        self.output.by_ref().take(4096).read_line(&mut line)?;
        let (mut result, len): (Result<SomiReply, String>, usize) = serde_json::from_str(&line)?;
        if len > 64 * 1024 * 1024 || (result.is_err() && len != 0) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        if let Ok(reply) = &mut result {
            reply.bytes.resize(len, 0);
            self.output.read_exact(&mut reply.bytes)?;
        }
        Ok(result)
    }
}
impl Drop for Pipes {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.child.wait();
    }
}

#[derive(Default)]
pub struct SomiClient(Mutex<Option<Pipes>>);
impl SomiClient {
    /// Called off the UI thread. Never replay a toggle after a broken pipe.
    pub fn request(&self, cmd: SomiCommand) -> Result<SomiReply, String> {
        let fail = "SOMI_UNAVAILABLE";
        let mut slot = self.0.lock().map_err(|_| fail)?;
        if slot.is_none() {
            *slot = Some(Pipes::start().map_err(|_| fail)?);
        }
        match slot.as_mut().unwrap().request(&cmd) {
            Ok(result) => result,
            Err(_) => {
                *slot = None;
                Err(fail.into())
            }
        }
    }
}
