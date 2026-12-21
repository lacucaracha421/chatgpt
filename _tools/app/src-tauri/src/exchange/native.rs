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
