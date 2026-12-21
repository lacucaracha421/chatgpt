//! Shared exchange host for Windows. Only an interactive, sync-enabled PC
//! session starts a receiver. Command-line checks have no network host.
use super::*;
use crate::library::{Library, MemoEditor};
use std::sync::atomic::{AtomicU64, AtomicUsize};
pub use super::firewall::{DirectReceive, OpenOutcome, OpenResult};

#[derive(Clone)]
pub(super) enum Host {
    Tauri(AppHandle),
    Pc(Arc<Library>, PathBuf),
}
impl Host {
    pub(super) fn library(&self) -> Option<Library> {
        match self {
            Self::Tauri(handle) => handle
                .state::<crate::commands::AppState>()
                .current_library(),
            Self::Pc(lib, _) => Some((**lib).clone()),
        }
    }
    pub(super) fn native_downloads(&self) -> Option<PathBuf> {
        match self {
            Self::Pc(_, path) => Some(path.join(FOLDER_NAME)),
            _ => None,
        }
    }
}

static BACKGROUND: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(0);
static UNSEEN: AtomicUsize = AtomicUsize::new(0);
pub(super) fn changed(unseen: usize) {
    UNSEEN.store(unseen, Ordering::Relaxed);
    REVISION.fetch_add(1, Ordering::Release);
}
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}
pub fn unread() -> usize {
    UNSEEN.load(Ordering::Relaxed)
}
pub fn set_background(hidden: bool) {
    BACKGROUND.store(hidden, Ordering::Relaxed);
}
pub(super) fn in_background() -> bool {
    BACKGROUND.load(Ordering::Relaxed)
}

impl MemoEditor {
    pub fn pc_start_exchange(&self, config: PathBuf, local: PathBuf, downloads: PathBuf) {
        if !config.is_absolute() || !local.is_absolute() || !downloads.is_absolute() {
            return;
        }
        start_host(
            Host::Pc(Arc::new(self.pc_library().clone()), downloads),
            Some(config),
            Some(local),
        );
    }
}

fn active() -> Result<&'static Host, String> {
    app()
        .filter(|a| matches!(a, Host::Pc(..)) && revision() > 0)
        .ok_or_else(|| "파일 전송 서비스 연결 필요".into())
}
pub struct Settings {
    pub configured: bool,
    pub state: &'static str,
    pub message: Option<String>,
    pub direct: DirectReceive,
}
pub fn settings(current: Option<DirectReceive>) -> Result<Settings, String> {
    active()?;
    let direct = current.unwrap_or_else(|| firewall::status(LAN_LISTENING.load(Ordering::Relaxed)));
    let s = lock();
    Ok(Settings {
        configured: matches!(s.token, TokenState::Present(_)),
        state: s.availability.state,
        message: s.availability.message.clone(),
        direct,
    })
}
pub fn allow_private_network() -> Result<OpenResult, String> {
    active()?;
    Ok(firewall::open(
        LAN_LISTENING.load(Ordering::Relaxed),
        lan::PORT,
    ))
}
/// Unknown credentials or outstanding transfers require explicit approval.
pub fn can_register_key() -> bool {
    let s = lock();
    matches!(s.token, TokenState::Missing)
        && s.jobs.is_empty()
        && s.incoming.is_empty()
        && s.stored.sends.is_empty()
        && s.cancels.is_empty()
        && s.declined.is_empty()
        && !s.outbox.iter().any(|t| t.state == "ready")
}

pub fn update_key(input: Option<String>) -> Result<(), String> {
    active()?;
    if input.as_ref().is_some_and(|s| s.trim().is_empty()) {
        return Err("전송 전용 키 입력 필요".into());
    }
    set_token(input)
}
pub fn refresh() -> Result<(), String> {
    active()?;
    lock().endpoint = None;
    wake_receiver();
    Ok(())
}

pub use super::{Availability, DeviceView, OutgoingRow, IncomingRow, ReceivedRow, Snapshot};

pub fn view(seen: bool) -> Result<Snapshot, String> {
    let host = active()?;
    if seen {
        mark_seen();
    }
    Ok(current_snapshot(host))
}
pub fn send(paths: Vec<PathBuf>, device: String) -> Result<usize, String> {
    let host = active()?;
    context(host).map_err(|e| e.message.unwrap_or_else(|| "서버 연결 확인 필요".into()))?;
    if lock().availability.state != "ready" {
        return Err("전송 서버 연결 확인 필요".into());
    }
    enqueue(paths, Some(device))
}
pub fn control(verb: &str, id: &str) -> Result<(), String> {
    active()?;
    let current = snapshot(&lock(), None);
    let out = current.outgoing.iter().find(|r| r.transfer_id == id);
    let incoming = current.incoming.iter().find(|r| r.transfer_id == id);
    match verb {
        "cancel" if out.is_some_and(|r| r.cancellable && r.state != "failed") => cancel(id.into()),
        "clear" if out.is_some_and(|r| r.cancellable && r.state == "failed") => cancel(id.into()),
        "decline" if incoming.is_some() => cancel(id.into()),
        "retry"
            if out.is_some_and(|r| r.retryable)
                || incoming.is_some_and(|r| r.state == "failed") =>
        {
            retry(id.into())
        }
        _ => return Err("전송 상태 변경됨 · 새로고침 필요".into()),
    }
    Ok(())
}
pub fn receipt(id: &str) -> Result<PathBuf, String> {
    active()?;
    received_path(id)
}
pub fn folder() -> Result<PathBuf, String> {
    let path = save_dir(active()?).ok_or("다운로드 폴더 확인 필요")?;
    fs::create_dir_all(&path).map_err(|_| "다운로드 폴더 생성 실패")?;
    mark_seen();
    Ok(path)
}
