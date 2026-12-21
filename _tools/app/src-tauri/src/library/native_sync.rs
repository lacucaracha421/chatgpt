//! Background work owned by one writable native PC library session.
use super::{authority_pass, error::LibraryError, Library, MemoEditor};
use crate::cloud::{
    backfill::BackfillControlState, client::SyncStatus, failure::CloudFailureReason, status_watch,
};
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

pub enum Event {
    Video(String),
    Assets,
    Collections,
    Bookmarks,
    Extension(bool),
    Authority(Health, bool),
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
    capture: SyncSender<()>,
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
    pub fn pc_sync_health(&self, acknowledge: bool) -> Result<serde_json::Value, &'static str> {
        let library = &self.0;
        if acknowledge {
            library
                .acknowledge_authority_drops()
                .map_err(|_| "취소 알림 확인 실패")?;
        }
        let mut health = library
            .authority_sync_health()
            .map_err(|_| "동기화 상태 확인 실패")?;
        let (authority, assets, stopped, authority_held, asset_held) =
            crate::workload::lane_health(library.root());
        health.authority_pass_failure = authority;
        health.asset_lane_failure = assets.or(library
            .asset_materialization_recovery_failure()
            .map_err(|_| "파일 복구 상태 확인 실패")?);
        health.assets.stopped = stopped;
        health.assets.held = asset_held;
        health.authority_held = authority_held;
        Ok(serde_json::json!(health))
    }
    /// Use the same authenticated, one-time extension exchange as the desktop settings.
    pub fn extension_pairing_link(&self) -> Result<(String, String), Health> {
        let link = self.0.create_extension_pairing()?;
        Ok((link.pairing_url, link.expires_at))
    }

    pub fn start_pc_sync(
        &self,
        events: mpsc::Sender<Event>,
        picker: impl Fn(bool) -> Option<PickerState> + Send + Sync + 'static,
    ) -> Option<PcSync> {
        let settings = super::home_editor::machine_settings()?;
        let config = settings.parent()?.to_owned();
        self.pc_use_machine_settings(settings);
        let (upload, uploads) = mpsc::sync_channel(1);
        let (poll, polls) = mpsc::sync_channel(1);
        let (capture, captures) = mpsc::sync_channel(1);
        let (board, boards) = mpsc::sync_channel(1);
        let (media, requests) = mpsc::sync_channel(1);
        let latest = Arc::new(std::sync::Mutex::new(None::<SyncStatus>));
        let pending = latest.clone();
        let sync = PcSync {
            session: Session {
                stop: Arc::new(AtomicBool::new(false)),
                picker: Arc::new(picker),
                events,
                upload: upload.clone(),
                capture: capture.clone(),
            },
            wake: vec![poll, capture, upload, board],
        };
        let library = self.0.clone();
        sync.worker("media", move |s| {
            while requests.recv().is_ok() {
                if s.stopped() {
                    break;
                }
                // Keep only the newest cursor while a large video is downloading.
                let status = pending
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .take();
                let Some(status) = status else { continue };
                let notified = AtomicBool::new(false);
                let result = library.run_asset_lane_with_progress(
                    &status,
                    crate::workload::is_restricted(),
                    &|asset| {
                        notified.store(true, Ordering::Release);
                        if asset
                            .content_type
                            .as_deref()
                            .is_some_and(|t| t.starts_with("video/"))
                        {
                            s.emit(Event::Video(asset.asset_id.clone()));
                        } else {
                            s.emit(Event::Assets);
                        }
                    },
                );
                let (code, stopped, held) = match &result {
                    Ok(lane) => (None, lane.stopped, lane.held),
                    Err(error) => (
                        Some(CloudFailureReason::from_error(error).code()),
                        false,
                        false,
                    ),
                };
                crate::workload::store_lane(library.root(), true, code, stopped, held);
                s.emit(Event::Media(match result {
                    Ok(r) => {
                        if r.changed && !notified.load(Ordering::Acquire) {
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
        sync.worker("authority", move |s| {
            authority(&library, &s, polls, |status| {
                *latest
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(status);
                let _ = media.try_send(());
            })
        })?;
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
                let fast = matches!(state, Health::Ready)
                    && !crate::workload::is_restricted()
                    && matches!(
                        library.cloud_backfill_control_state(),
                        Ok(BackfillControlState::Running)
                    );
                let _ = uploads.recv_timeout(Duration::from_secs(if fast { 2 } else { 10 }));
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
        if let Some(base) = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
        {
            crate::card_cutouts::start_native(&self.0, base.join("com.lakomics.desktop"));
        }
        Some(sync)
    }
}

const WAKE_CHECK: Duration = Duration::from_millis(100);

fn wake_on_change(schedule: &mut authority_pass::AuthoritySchedule, now: Instant) {
    let remote = status_watch::take_authority_wake();
    let local = authority_pass::take_local_work();
    if remote || local {
        schedule.wake(now);
    }
}

fn authority(library: &Library, s: &Session, polls: Receiver<()>, media: impl Fn(SyncStatus)) {
    let mut watcher = status_watch::Supervisor::default();
    let mut schedule = authority_pass::AuthoritySchedule::new(Instant::now());
    while !s.stopped() {
        let now = Instant::now();
        watcher.tick(Some(library), now);
        if status_watch::take_captures_signal() {
            let _ = s.capture.try_send(());
        }
        if status_watch::take_publication_wake() {
            let _ = s.upload.try_send(());
        }
        wake_on_change(&mut schedule, now);
        if schedule.due(now) {
            schedule.begin();
            let mut changed = false;
            let mut live = false;
            let health = match library.run_authority_pass() {
                Ok((r, status)) => {
                    crate::workload::store_lane(library.root(), false, r.failure, false, r.held);
                    changed = r.changed();
                    live = r.live;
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
                        media(status);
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
                Err(e) => {
                    crate::workload::store_lane(
                        library.root(),
                        false,
                        Some(CloudFailureReason::from_error(&e).code()),
                        false,
                        false,
                    );
                    e.into()
                }
            };
            s.emit(Event::Authority(health, live));
            schedule.finished(
                changed,
                crate::workload::is_restricted(),
                false,
                Instant::now(),
            );
        }
        if polls.recv_timeout(WAKE_CHECK).is_ok() {
            schedule.wake(Instant::now());
        }
    }
    watcher.tick(None, Instant::now());
}

fn upload_pending(library: &Library) -> Result<Health, LibraryError> {
    if !library.cloud_sync_config()?.enabled {
        return Ok(Health::Off);
    }
    library.ensure_cloud_send()?;
    // Dispatch only already configured, due publications. Never start or resume a historical scan.
    library.run_saved_mobile_publications()?;
    let control = library.cloud_backfill_control_state()?;
    if control == BackfillControlState::Paused {
        return Ok(Health::Held);
    }
    let pending: bool = library.connection()?.query_row(
        "SELECT EXISTS(SELECT 1 FROM cloud_sync_queue WHERE entity_type='asset' AND operation='upsert' AND status='pending')",
        [], |r| r.get(0))?;
    // A running queue also needs a final empty tick to settle its persisted
    // state. Never seed here: only explicit confirmation can expand its scope.
    if pending || control == BackfillControlState::Running {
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

#[cfg(test)]
mod tests {
    use super::*;
    use status_watch::tests::{eventually, LongPollServer, RunningWatcher, Serve};

    #[test]
    fn saved_asset_interrupts_an_idle_pc_pass() {
        let server = LongPollServer::start(Serve::LongPoll, 50);
        server.change(|doc| doc.asset_cursor = Some(5));
        let _watch = RunningWatcher::start(&server.base, 12345);
        assert!(eventually(Duration::from_secs(5), || {
            server.status_requests().len() == 2 && status_watch::is_live(&server.base)
        }));
        let mut schedule = authority_pass::AuthoritySchedule::new(Instant::now());
        wake_on_change(&mut schedule, Instant::now());
        for _ in 0..3 {
            schedule.begin();
            schedule.finished(false, false, false, Instant::now());
        }
        let start = Instant::now();
        assert!(!schedule.due(start + Duration::from_secs(59)));
        server.change(|doc| doc.asset_cursor = Some(6));
        loop {
            thread::sleep(WAKE_CHECK);
            let now = Instant::now();
            wake_on_change(&mut schedule, now);
            if schedule.due(now) {
                let status =
                    status_watch::live_status(&server.base, status_watch::unix_now()).unwrap();
                if status.domains[0].cursor == 6 {
                    break;
                }
                schedule.begin();
                schedule.finished(false, false, false, now);
            }
            assert!(start.elapsed() < Duration::from_secs(3));
        }
        eprintln!("PC asset wake after {:?}", start.elapsed());
    }
}
