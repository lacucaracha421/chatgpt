//! Background work owned by one writable native PC library session.
use super::{authority_pass, error::LibraryError, Library, MemoEditor};
use crate::cloud::{backfill::BackfillControlState, client::SyncStatus};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub struct PickerState {
    pub privacy_mode: bool,
    pub nsfw_filter: bool,
    pub order_ids: Vec<String>,
    pub pinned_ids: Vec<String>,
}

#[derive(Clone, Copy)]
pub enum Event {
    Assets,
    Collections,
    Bookmarks,
    Extension(bool),
    Authority(Health),
    Media(Health),
    Capture(Health),
    Upload(Health),
    Somi(Health),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Ready,
    Off,
    Held,
    Retry,
    Review,
}

impl From<LibraryError> for Health {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::CloudSyncHeld => Health::Held,
            _ => Health::Retry,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Session {
    stop: Arc<AtomicBool>,
    pub(crate) picker: Arc<dyn Fn(bool) -> Option<PickerState> + Send + Sync>,
    events: mpsc::Sender<Event>,
    upload: SyncSender<()>,
}

impl Session {
    pub(crate) fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub(crate) fn ingested(&self) {
        self.emit(Event::Assets);
        let _ = self.upload.try_send(());
    }
    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
    }
}

pub struct PcSync {
    session: Session,
    wake: Vec<SyncSender<()>>,
}

impl Drop for PcSync {
    fn drop(&mut self) {
        self.session.stop.store(true, Ordering::Release);
        self.refresh();
    }
}

impl PcSync {
    pub fn refresh(&self) {
        for lane in &self.wake {
            let _ = lane.try_send(());
        }
    }

    fn worker(&self, name: &str, run: impl FnOnce(Session) + Send + 'static) -> Option<()> {
        let session = self.session.clone();
        thread::Builder::new()
            .name(format!("pc-{name}"))
            .spawn(move || run(session))
            .ok()?;
        Some(())
    }
}

impl MemoEditor {
    pub fn start_pc_sync(
        &self,
        events: mpsc::Sender<Event>,
        picker: impl Fn(bool) -> Option<PickerState> + Send + Sync + 'static,
    ) -> Option<PcSync> {
        let settings = super::home_editor::machine_settings()?;
        let config = settings.parent()?.to_owned();
        self.0.use_machine_settings(settings);
        let (upload, uploads) = mpsc::sync_channel(1);
        let (poll, polls) = mpsc::sync_channel(1);
        let (capture, captures) = mpsc::sync_channel(1);
        let (board, boards) = mpsc::sync_channel(1);
        let (media, requests) = mpsc::sync_channel(1);
        let sync = PcSync {
            session: Session {
                stop: Arc::new(AtomicBool::new(false)),
                picker: Arc::new(picker),
                events,
                upload: upload.clone(),
            },
            wake: vec![poll, capture, upload, board],
        };
        let library = self.0.clone();
        sync.worker("media", move |s| {
            while let Ok(status) = requests.recv() {
                if s.stopped() {
                    break;
                }
                let result = library.run_asset_lane(&status, crate::workload::is_restricted());
                s.emit(Event::Media(match result {
                    Ok(r) => {
                        if r.changed {
                            s.emit(Event::Assets);
                        }
                        if r.held {
                            Health::Held
                        } else if r.stopped
                            || r.materialization_failures > 0
                            || !r.lifecycle_failures.is_empty()
                        {
                            Health::Retry
                        } else {
                            Health::Ready
                        }
                    }
                    Err(e) => e.into(),
                }));
            }
        })?;
        let library = self.0.clone();
        sync.worker("authority", move |s| authority(&library, &s, polls, media))?;
        let library = self.0.clone();
        sync.worker("extension", move |s| {
            let mut listening = false;
            while !s.stopped() {
                if !listening {
                    listening =
                        crate::extension_api::start_native(&config, library.clone(), s.clone());
                    s.emit(Event::Extension(listening));
                }
                let mut delay = 10;
                let state = match library.sync_next_cloud_capture(&|_| s.ingested()) {
                    Ok(r) => {
                        if r.classification_changed > 0 || r.added > 0 {
                            s.emit(Event::Assets);
                        }
                        if r.acknowledged > 0 {
                            delay = 1;
                        }
                        if r.failed > 0 {
                            Health::Retry
                        } else if r.review_pending > 0 {
                            Health::Review
                        } else if matches!(library.cloud_capture_enabled(), Ok(false)) {
                            Health::Off
                        } else {
                            Health::Ready
                        }
                    }
                    Err(e) => {
                        delay = 30;
                        e.into()
                    }
                };
                s.emit(Event::Capture(state));
                let _ = captures.recv_timeout(Duration::from_secs(delay));
            }
        })?;
        let library = self.0.clone();
        sync.worker("uploads", move |s| {
            while !s.stopped() {
                let state = upload_pending(&library).unwrap_or_else(Health::from);
                s.emit(Event::Upload(state));
                let _ = uploads.recv_timeout(Duration::from_secs(10));
            }
        })?;
        let library = self.0.clone();
        sync.worker("somi", move |s| {
            while !s.stopped() {
                let state = sync_board(&library, &s).unwrap_or_else(Health::from);
                s.emit(Event::Somi(state));
                let _ = boards.recv_timeout(Duration::from_secs(45));
            }
        })?;
        Some(sync)
    }
}

fn authority(library: &Library, s: &Session, polls: Receiver<()>, media: SyncSender<SyncStatus>) {
    let mut schedule = authority_pass::AuthoritySchedule::new(Instant::now());
    while !s.stopped() {
        let now = Instant::now();
        if authority_pass::take_local_work() {
            schedule.wake(now);
        }
        if schedule.due(now) {
            schedule.begin();
            let mut changed = false;
            let health = match library.run_authority_pass() {
                Ok((r, status)) => {
                    changed = r.changed();
                    if r.assets || r.albums || r.classifications {
                        s.emit(Event::Assets);
                    }
                    if r.collections {
                        s.emit(Event::Collections);
                    }
                    if r.bookmarks {
                        s.emit(Event::Bookmarks);
                    }
                    let ready = status.is_some();
                    if let Some(status) = status {
                        let _ = media.try_send(status);
                    }
                    if r.held {
                        Health::Held
                    } else if r.unauthorized || r.failure.is_some() {
                        Health::Retry
                    } else if ready {
                        Health::Ready
                    } else {
                        Health::Off
                    }
                }
                Err(e) => e.into(),
            };
            s.emit(Event::Authority(health));
            schedule.finished(
                changed,
                crate::workload::is_restricted(),
                false,
                Instant::now(),
            );
        }
        if polls.recv_timeout(Duration::from_secs(1)).is_ok() {
            schedule.wake(Instant::now());
        }
    }
}

fn upload_pending(library: &Library) -> Result<Health, LibraryError> {
    if !library.cloud_sync_config()?.enabled {
        return Ok(Health::Off);
    }
    library.ensure_cloud_send()?;
    // Dispatch only already configured, due publications. Never start or resume a historical scan.
    library.run_saved_mobile_publications()?;
    if library.cloud_backfill_control_state()? != BackfillControlState::Idle {
        return Ok(Health::Held);
    }
    let pending: bool = library.connection()?.query_row(
        "SELECT EXISTS(SELECT 1 FROM cloud_sync_queue WHERE entity_type='asset' AND operation='upsert' AND status='pending')",
        [], |r| r.get(0))?;
    if pending {
        let r = library.run_cloud_backfill_cycle()?;
        if r.retry_scheduled + r.permanent_failures > 0 {
            return Ok(Health::Retry);
        }
    }
    Ok(Health::Ready)
}

fn sync_board(library: &Library, s: &Session) -> Result<Health, LibraryError> {
    #[cfg(windows)]
    let data = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    #[cfg(not(windows))]
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|d| std::path::PathBuf::from(d).join(".local/share"))
        });
    let Some(path) = data
        .filter(|d| d.is_absolute())
        .map(|d| d.join("com.lakomics.desktop/somi/somi.db"))
    else {
        return Ok(Health::Off);
    };
    if !path.is_file() {
        return Ok(Health::Off);
    }
    library.ensure_cloud_send()?;
    let Some((client, token)) = library.authority_client()? else {
        return Ok(Health::Off);
    };
    let db = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    let remote = crate::cloud::client::somi::SomiRemote {
        client: &client,
        token: token.expose(),
    };
    match crate::somi::native::sync_saved(db, client.base(), &remote) {
        Ok(Some(changed)) => {
            if changed {
                s.emit(Event::Bookmarks);
            }
            Ok(Health::Ready)
        }
        Ok(None) => Ok(Health::Off),
        Err(_) => Ok(Health::Retry),
    }
}
