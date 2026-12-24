//! Native queue consumer. One complete asset result is the publication unit.
#[cfg(test)]
use super::character_autotag;
use super::{
    character_autotag::{Context, Job, Prediction, ReviewState},
    character_scan::{same_person, ScanResult},
    character_shadow_queue as shadow_queue,
    character_sources::Source,
    character_worker::{RuntimeConfig, BASELINE},
    characters::{Error, Result},
    Library,
};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    io::Write,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};

/// Lightweight mode admits one fresh job per budget.
const FRESH_JOB_BUDGET: Duration = Duration::from_secs(180);
/// An idle owner re-checks the queue at least this often, so a change that no wake
/// reported (for example a write from outside `Library::connection`) is delayed, not lost.
const IDLE_SAFETY_TIMEOUT: Duration = Duration::from_secs(60);
const WORKER_IDLE_RELEASE: Duration = Duration::from_secs(30 * 60);
/// Cadence of the in-memory checks (stop, library lease, lightweight mode) while waiting,
/// and of the re-check after a failed turn or a turn that only changed queue rows itself.
/// No database work happens at this cadence.
const RECHECK: Duration = Duration::from_millis(500);

fn fresh_job_due(last: Option<Instant>, now: Instant) -> bool {
    last.is_none_or(|last| now.duration_since(last) >= FRESH_JOB_BUDGET)
}

/// Tables whose changes can give the native owner something to do: queued, delayed or
/// completed jobs (S36 catch-up), history refreshes and their items, and the pause flags.
pub(crate) fn is_queue_table(table: &str) -> bool {
    matches!(
        table,
        "character_autotag_jobs"
            | "character_autotag_control"
            | "character_shadow_jobs"
            | "character_reference_refreshes"
            | "character_reference_refresh_items"
            | "character_reference_reinforcement_queue"
            | "character_reference_reinforcement_runs"
    )
}

thread_local! {
    /// Set on the owner loop's own thread: its queue writes never wake itself.
    static OWNER_THREAD: Cell<bool> = const { Cell::new(false) };
    /// The owner changed queue rows during the current turn.
    static OWNER_WROTE: Cell<bool> = const { Cell::new(false) };
}

/// Wake signal of the idle native owner. `Library::connection` reports every released
/// connection that changed a [`is_queue_table`] row (after its commit, while it still
/// holds the database lock); in-memory work sources (stop, restart, shadow backfill)
/// notify directly. The generation makes a wake that arrives during a turn count.
#[derive(Debug, Default)]
pub(crate) struct Wake {
    // Temporary viewer/visibility hold for the standalone PC. Never persist
    // this as the user's pause setting or discard an in-flight backfill.
    suspended: AtomicBool,
    pub(super) auto_file: AtomicBool,
    pub(super) pending_images: std::sync::atomic::AtomicUsize,
    generation: Mutex<u64>,
    condvar: Condvar,
    /// Connections the owner loop's thread opened (library and S36 cache).
    #[cfg(test)]
    owner_connections: std::sync::atomic::AtomicUsize,
}
impl Wake {
    pub(super) fn suspend(&self, value: bool) {
        if self.suspended.swap(value, Ordering::AcqRel) != value {
            self.notify();
        }
    }

    pub(crate) fn notify(&self) {
        *self
            .generation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) += 1;
        self.condvar.notify_all();
    }
    /// A released library connection changed queue rows.
    pub(crate) fn queue_changed(&self) {
        if OWNER_THREAD.with(Cell::get) {
            OWNER_WROTE.with(|wrote| wrote.set(true));
        } else {
            self.notify();
        }
    }
    #[cfg(test)]
    pub(crate) fn connection_opened(&self) {
        if OWNER_THREAD.with(Cell::get) {
            self.owner_connections.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn generation(&self) -> u64 {
        *self
            .generation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
    /// Blocks until a wake after `seen`, `deadline`, or `interrupted()` (checked in memory
    /// every [`RECHECK`]).
    fn wait(&self, seen: u64, deadline: Instant, interrupted: impl Fn() -> bool) {
        loop {
            let now = Instant::now();
            if now >= deadline || interrupted() {
                return;
            }
            let generation = self
                .generation
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if *generation != seen {
                return;
            }
            drop(
                self.condvar
                    .wait_timeout(generation, (deadline - now).min(RECHECK))
                    .unwrap_or_else(std::sync::PoisonError::into_inner),
            );
        }
    }
}
#[cfg(test)]
mod workload_tests {
    use super::*;
    #[test]
    fn workload_fresh_jobs_have_a_three_minute_budget() {
        let now = Instant::now();
        assert!(fresh_job_due(None, now));
        assert!(!fresh_job_due(Some(now), now + Duration::from_secs(179)));
        assert!(fresh_job_due(Some(now), now + Duration::from_secs(180)));
    }
}

#[derive(Debug, PartialEq, Eq)]
struct PreparedKey {
    runtime: String,
    targets: Vec<(String, String, Vec<(String, String, String)>)>,
}
#[derive(Debug)]
struct PreparedReferences {
    key: PreparedKey,
    sources: BTreeMap<String, Arc<Source>>,
}
impl PreparedReferences {
    fn check_identity(&self, library: &Library) -> Result<()> {
        for source in self.sources.values() {
            source.check_identity(library)?;
        }
        Ok(())
    }
}

type TrainingSources = BTreeMap<String, Arc<Source>>;

#[derive(Debug)]
struct AugmentationTraining {
    context: Context,
    snapshot_id: String,
    body: Value,
    paths: BTreeMap<String, (String, String)>,
    sources: Arc<TrainingSources>,
    bytes: u64,
    ready: bool,
}

fn training_file(mut body: Value, sources: &TrainingSources) -> Result<tempfile::NamedTempFile> {
    body["policy"] = super::character_augmentation::policy();
    for asset in body["assets"].as_array_mut().ok_or(Error::Stale)? {
        let id = asset["id"].as_str().ok_or(Error::Stale)?;
        asset["path"] = json!(sources.get(id).ok_or(Error::Stale)?.path());
    }
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(&serde_json::to_vec(&body)?)?;
    file.flush()?;
    Ok(file)
}

struct AugmentationResult {
    snapshot_id: String,
    sources: Arc<TrainingSources>,
    query_identity: Value,
    response: Value,
}

#[derive(Debug, Default)]
pub(super) struct Engine {
    running: bool,
    stop: Arc<AtomicBool>,
    active: Option<String>,
    active_series_name: Option<String>,
    active_target_name: Option<String>,
    active_target_index: usize,
    active_reconsideration: bool,
    active_cause: Option<String>,
    total: usize,
    compared: usize,
    error: Option<String>,
    config: Option<RuntimeConfig>,
    next_config: Option<RuntimeConfig>,
    prepared_references: Option<Arc<PreparedReferences>>,
    training: Option<AugmentationTraining>,
    /// Assets already checked by the S36 catch-up in this run.
    s36_checked: BTreeSet<String>,
    last_fresh_attempt: Option<Instant>,
    /// Loop turns that ran the queue checks, and those that found nothing to do.
    turns: u64,
    idle_turns: u64,
}
#[cfg(test)]
impl Engine {
    pub(super) fn shadow_fixture(config: RuntimeConfig) -> Self {
        Self {
            running: true,
            config: Some(config),
            ..Self::default()
        }
    }
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveWork {
    active: bool,
    series_name: Option<String>,
    target_name: Option<String>,
    cause: Option<String>,
    fresh_remaining: usize,
    reconsideration_remaining: usize,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    running: bool,
    work_active: bool,
    automation_enabled: bool,
    /// The broad-folder character recognition rule (library setting, default off).
    broad_folder_enabled: bool,
    paused: bool,
    completed: i64,
    confirmed: i64,
    /// Moves only when a character definition table changes (see `character_changes`).
    definition_revision: u64,
    /// Automatic analysis results per series id since launch (absent: none yet).
    series_revisions: std::collections::BTreeMap<String, u64>,
    history_refresh_active: bool,
    active_work: ActiveWork,
    history_refreshes: Vec<super::character_reference_refresh::ReferenceRefreshProgress>,
    persistent_error: Option<String>,
    #[serde(skip)]
    shadow: shadow_queue::Counts,
}
impl Library {
    fn publish_character_activities(&self) {
        let Ok(status) = self.character_incremental_status() else { return; };
        let work = &status.active_work;
        let remaining = if status.automation_enabled {
            work.fresh_remaining + work.reconsideration_remaining
        } else {
            0
        };
        self.character_wake.pending_images.store(remaining, Ordering::Release);
        for (key, kind, label, remaining, active) in [
            ("character-fresh", "character_fresh", "새 이미지 분석", work.fresh_remaining, work.active && work.cause.as_deref() != Some("reconsideration")),
            ("character-reconsideration", "character_reconsideration", "캐릭터 재검토", work.reconsideration_remaining, work.active && work.cause.as_deref() == Some("reconsideration")),
        ] {
            if remaining > 0 || active {
                let reason = if status.paused { Some("일시 정지됨") }
                    else if crate::workload::is_restricted() && kind == "character_reconsideration" { Some("절약 모드") } else { None };
                crate::activities::report(key, kind, label, if reason.is_some() { "paused" } else if active { "running" } else { "queued" }, 0, None,
                    Some(format!("{remaining}개 남음")), Some("character"), reason.map(str::to_owned), None);
            } else { crate::activities::finish(key, None); }
        }
        crate::activities::finish_missing("character_history", &status.history_refreshes.iter().map(|refresh| format!("character-history:{}", refresh.target_id)).collect::<Vec<_>>());
        for refresh in &status.history_refreshes {
            crate::activities::report(&format!("character-history:{}", refresh.target_id), "character_history", "과거 미분류 갱신",
                match refresh.state.as_str() { "completed" => "done", "failed" => "failed", "running" if !status.paused && !crate::workload::is_restricted() => "running", _ => "queued" },
                refresh.processed as u64, refresh.total.map(|n| n as u64), Some(format!("{} / {}", refresh.series_name, refresh.target_name)), Some("character"),
                if status.paused { Some("일시 정지됨".into()) } else if crate::workload::is_restricted() { Some("절약 모드".into()) } else { None },
                (refresh.state == "failed").then(|| "캐릭터에서 다시 갱신해 주세요".into()));
        }
        let (preparing, scoring_enabled) = {
            let engine = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                engine.training.as_ref().is_some_and(|training| !training.ready),
                engine.config.as_ref().is_some_and(|config| config.shadow_model.is_some()),
            )
        };
        let reason = if status.paused { Some("일시 정지됨".into()) }
            else if crate::workload::is_restricted() { Some("절약 모드".into()) } else { None };
        for (key, kind, label, pending, detail) in [
            (
                "character-augmentation",
                "character_augmentation",
                "보조 인식 준비",
                preparing,
                None,
            ),
            (
                "character-shadow",
                "character_shadow",
                "학습 인식 점수",
                status.shadow.remaining > 0,
                Some(status.shadow.detail()),
            ),
        ] {
            if pending {
                let paused = if kind == "character_shadow" && !scoring_enabled {
                    Some("학습 인식 꺼짐".into())
                } else if !status.automation_enabled {
                    Some("일시 정지됨".into())
                } else {
                    reason.clone()
                };
                crate::activities::report(
                    key,
                    kind,
                    label,
                    if paused.is_some() { "paused" } else { "queued" },
                    0,
                    None,
                    detail,
                    Some("character"),
                    paused,
                    None,
                );
            } else {
                crate::activities::finish(key, None);
            }
        }
        self.publish_shadow_backfill_activity(false);
    }
    pub(crate) fn wake_auto_characters(&self) -> bool {
        let running = self.character_incremental.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner).running;
        if running { self.character_wake.notify(); }
        running
    }
    pub fn start_character_incremental(&self, config: RuntimeConfig) {
        let mut engine = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if engine.running {
            if engine.config.as_ref() != Some(&config) {
                engine.next_config = Some(config);
                engine.stop.store(true, Ordering::Release);
                self.character_wake.notify();
            }
            return;
        }
        if engine.config.as_ref() != Some(&config) {
            engine.training = None;
        }
        engine.config = Some(config.clone());
        engine.next_config = None;
        engine.running = true;
        engine.error = None;
        engine.stop = Arc::new(AtomicBool::new(false));
        let stop = engine.stop.clone();
        let library = self.clone();
        drop(engine);
        if let Err(error) = self.recover_character_autotag() {
            let mut e = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            e.running = false;
            e.error = Some(error.to_string());
            return;
        }
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                library.incremental_loop(config, stop.clone())
            }));
            let mut engine = library
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            engine.running = false;
            engine.active = None;
            engine.active_series_name = None;
            engine.active_target_name = None;
            engine.active_target_index = 0;
            engine.active_reconsideration = false;
            engine.active_cause = None;
            if result.is_err() {
                engine.error = Some("자동 분석 작업이 중단되었습니다. 재개해 주세요.".into());
            }
            let next = engine.next_config.take();
            drop(engine);
            library.character_shadow_backfill_cancel();
            if let Some(config) = next {
                library.start_character_incremental(config);
            }
        });
    }
    pub(crate) fn stop_character_incremental(&self) {
        self.character_shadow_backfill_cancel();
        let mut engine = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        engine.next_config = None;
        engine.stop.store(true, Ordering::Release);
        engine.prepared_references = None;
        engine.training = None;
        drop(engine);
        self.character_wake.notify();
    }
    /// Wakes the idle native owner for work that no queue-table write announces.
    pub(crate) fn wake_character_incremental(&self) {
        self.character_wake.notify();
    }
    pub(super) fn character_shadow_backfill_available(&self) -> Result<()> {
        if crate::workload::is_restricted() {
            return Err(Error::Invalid(
                "절약 모드가 끝난 뒤 기존 이미지 학습 인식 준비를 시작해 주세요.",
            ));
        }
        let engine = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !engine.running
            || engine.stop.load(Ordering::Acquire)
            || !engine
                .config
                .as_ref()
                .is_some_and(|config| config.shadow_model.is_some())
        {
            return Err(Error::Invalid(
                "분석 환경과 학습 인식 준비를 켠 뒤 다시 시도해 주세요.",
            ));
        }
        Ok(())
    }
    /// True while automatic character analysis has work running or waiting; heavy
    /// background jobs of other features hold back so only one model process runs.
    pub(crate) fn character_work_active(&self) -> bool {
        self.character_incremental_status().map_or(false, |status| status.work_active)
    }
    pub fn character_incremental_status(&self) -> Result<Status> {
        let (running, work_active, persistent_error, mut active_work) = {
            let e = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                e.running,
                e.active.is_some(),
                e.error.clone(),
                ActiveWork {
                    active: e.active.is_some(),
                    series_name: e.active_series_name.clone(),
                    target_name: e.active_target_name.clone(),
                    cause: e.active_cause.clone(),
                    fresh_remaining: 0,
                    reconsideration_remaining: 0,
                },
            )
        };
        let c = self.connection()?;
        let (paused, completed, confirmed, pending, history_refresh_active, automation_enabled, broad_folder_enabled) = c.query_row(
            &format!("SELECT reference_refresh_paused,completed,confirmed,
                EXISTS(SELECT 1 FROM character_autotag_jobs j WHERE state='pending' AND {scope}),
                EXISTS(SELECT 1 FROM character_reference_refreshes WHERE state IN ('pending','running')),
                NOT paused,broad_folder_scope
             FROM character_autotag_control WHERE singleton=1", scope = super::character_scope::JOB_SCOPE_ALLOWED_SQL),
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, bool>(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )?;
        active_work.fresh_remaining = c
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM character_autotag_jobs j
            WHERE state IN ('pending','processing') AND cause<>'reconsideration' AND {}",
                    super::character_scope::JOB_SCOPE_ALLOWED_SQL
                ),
                [],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as usize;
        active_work.reconsideration_remaining = c
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM character_autotag_jobs j
            WHERE state IN ('pending','processing') AND cause='reconsideration' AND {}",
                    super::character_scope::JOB_SCOPE_ALLOWED_SQL
                ),
                [],
                |r| r.get::<_, i64>(0),
            )?
            .max(0) as usize;
        let history_refreshes = super::character_reference_refresh::refresh_progress(&c)?;
        Ok(Status {
            running,
            work_active: work_active || pending,
            automation_enabled,
            broad_folder_enabled,
            paused,
            completed,
            confirmed,
            definition_revision: self.character_changes.definition_revision(),
            series_revisions: self.character_changes.series_revisions(),
            history_refresh_active,
            active_work,
            history_refreshes,
            persistent_error,
            shadow: shadow_queue::counts(&c)?,
        })
    }
    /// Measurement entry for `perf_probe` only: starts the native owner from the saved
    /// runtime settings with the worker executable replaced by `python`, so a probe
    /// can observe the idle loop without any model process being able to start.
    #[doc(hidden)]
    pub fn start_character_incremental_for_probe(
        &self,
        script: std::path::PathBuf,
        settings: &std::path::Path,
        python: std::path::PathBuf,
    ) -> Result<()> {
        let mut config = RuntimeConfig::configured(script, settings)?;
        config.python = python;
        self.start_character_incremental(config);
        Ok(())
    }
    /// (turns, idle turns) of the native owner loop since this Library opened.
    #[doc(hidden)]
    pub fn character_incremental_turns(&self) -> (u64, u64) {
        let engine = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (engine.turns, engine.idle_turns)
    }
    /// Turns the broad-folder rule on or off. Nothing is deleted: while off, broad-folder
    /// images get no new jobs and their candidates are hidden; turning it back on shows
    /// them again and lets waiting jobs run.
    pub fn set_character_broad_folder_scope(&self, enabled: bool) -> Result<()> {
        self.connection()?.execute(
            "UPDATE character_autotag_control SET broad_folder_scope=?1 WHERE singleton=1",
            [enabled],
        )?;
        self.character_wake.notify();
        Ok(())
    }
    pub fn set_character_incremental_paused(&self, paused: bool) -> Result<()> {
        self.connection()?.execute(
            "UPDATE character_autotag_control SET paused=?1 WHERE singleton=1",
            [paused],
        )?;
        crate::activities::pause_group("character", paused.then(|| "일시 정지됨".into()));
        self.character_wake.notify();
        Ok(())
    }
    /// Runs queue turns back to back while they make progress; otherwise blocks on
    /// [`Wake`] until new work is reported, the earliest delayed job is due, or the
    /// safety timeout passes. Stop, library release and lightweight-mode changes are
    /// noticed in memory within [`RECHECK`].
    fn incremental_loop(&self, config: RuntimeConfig, stop: Arc<AtomicBool>) {
        OWNER_THREAD.with(|owner| owner.set(true));
        let mut sweep = super::character_unassigned::Sweep::default();
        let mut discovery = BTreeSet::<String>::new();
        let mut check_initializations = true;
        let wake = self.character_wake.clone();
        let interrupted = |restricted: bool| {
            let stop = stop.clone();
            move || {
                stop.load(Ordering::Acquire)
                    || Arc::strong_count(&self.lease) <= 1
                    || crate::workload::is_restricted() != restricted
            }
        };
        while !stop.load(Ordering::Acquire) && Arc::strong_count(&self.lease) > 1 {
            let generation = wake.generation();
            if wake.suspended.load(Ordering::Acquire) {
                wake.wait(generation, Instant::now() + IDLE_SAFETY_TIMEOUT,
                    interrupted(crate::workload::is_restricted()));
                continue;
            }
            let _manual_scope = crate::auto_jobs::ManualScope::owner(self, "characters");
            let manual = crate::auto_jobs::manual(self, "characters");
            self.publish_character_activities();
            let seen = wake.generation();
            OWNER_WROTE.with(|wrote| wrote.set(false));
            let restricted = crate::workload::is_restricted() && !manual;
            if restricted {
                self.character_worker_pool.release();
                let mut engine = self
                    .character_incremental
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                engine.prepared_references = None;
                engine.training = None;
                if let Some(last) = engine
                    .last_fresh_attempt
                    .filter(|last| !fresh_job_due(Some(*last), Instant::now()))
                {
                    drop(engine);
                    wake.wait(seen, last + FRESH_JOB_BUDGET, interrupted(restricted));
                    continue;
                }
            }
            let attempt = (|| -> Result<bool> {
                let worker_paused: bool = self.connection()?.query_row(
                    "SELECT paused FROM character_autotag_control WHERE singleton=1",
                    [],
                    |row| row.get(0),
                )?;
                if worker_paused && !manual || crate::auto_jobs::stopped(self, "characters") {
                    return Ok(false);
                }
                if !manual && !crate::workload::is_restricted() {
                    if check_initializations {
                        self.queue_reference_initializations()?;
                        check_initializations = false;
                    }
                    match self.advance_character_reference_reinforcement() {
                        Ok(true) => return Ok(true),
                        Ok(false) => {}
                        Err(error) => {
                            // A stale/unavailable reinforcement source must not hold up
                            // recognition or the rest of this owner's background work.
                            self.character_incremental
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .error = Some(error.to_string());
                        }
                    }
                }
                let Some(job) = self.claim_character_autotag()? else {
                    if manual || crate::auto_jobs::manual_active(self, "characters") {
                        return Ok(false);
                    }
                    if crate::workload::is_restricted() {
                        return Ok(false);
                    }
                    if self.advance_character_reference_refresh(32)? > 0 {
                        return Ok(true);
                    }
                    if crate::workload::is_restricted() {
                        return Ok(false);
                    }
                    // Preserve native augmentation warm-up priority as well.
                    if self
                        .advance_character_augmentation(&config, stop.clone())
                        .unwrap_or(false)
                    {
                        return Ok(true);
                    }
                    if crate::workload::is_restricted() {
                        return Ok(false);
                    }
                    if self.advance_character_shadow(&config, stop.clone())? {
                        return Ok(true);
                    }
                    if crate::workload::is_restricted() {
                        return Ok(false);
                    }
                    if self.advance_character_shadow_backfill(&config, stop.clone()) {
                        return Ok(true);
                    }
                    if crate::workload::is_restricted() {
                        return Ok(false);
                    }
                    // Coalesce a burst of new saves per series. Keep comparison off
                    // the import path and behind the normal recognition queue.
                    if config.shadow_model.is_some() && !config.s36_shadow_disabled {
                        if let Some(id)=discovery.pop_first(){
                            if let Err(error)=self.discover_series(config.clone(),&id,true,stop.clone()){
                                eprintln!("Character discovery deferred: {error}");
                            }
                            return Ok(true);
                        }
                    }
                    if wake.auto_file.load(Ordering::Acquire) && crate::workload::startup_background_ready() {
                        return sweep.advance(self, config.shadow_model.is_some());
                    }
                    return Ok(false);
                };
                if self.supersede_invalid_reference_refresh_job(&job)? {
                    return Ok(true);
                }
                {
                    let mut e = self
                        .character_incremental
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    e.last_fresh_attempt = Some(Instant::now());
                    e.active = Some(job.asset_id.clone());
                    e.active_series_name = None;
                    e.active_target_name = None;
                    e.active_target_index = 0;
                    e.active_reconsideration = job.cause == "reconsideration";
                    e.active_cause = Some(job.cause.clone());
                    e.total = 0;
                    e.compared = 0;
                }
                crate::auto_jobs::owner_started(self, "characters");
                self.publish_character_activities();
                let outcome = self.compare_incremental_asset(&job, &config, stop.clone());
                if outcome.is_ok()
                    && job.cause == "ingestion"
                    && config.shadow_model.is_some()
                    && !config.s36_shadow_disabled
                {
                    if let Ok(Some(series))=self.read_without_lock(|db| {
                        use rusqlite::OptionalExtension;
                        Ok(db.query_row("WITH RECURSIVE path(id) AS (
                        SELECT classification_id FROM asset_classifications WHERE asset_id=?1
                        UNION SELECT c.parent_id FROM classification_entries c JOIN path p ON p.id=c.id)
                        SELECT s.classification_id FROM path p JOIN character_series s ON s.classification_id=p.id
                        WHERE s.auto_classify AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t
                        ON t.id=r.target_id WHERE r.asset_id=?1 AND t.role='character') LIMIT 1",
                        [&job.asset_id],|r|r.get::<_,String>(0)).optional()?)
                    }){discovery.insert(series);}
                }
                if !crate::auto_jobs::manual_active(self, "characters") {
                    crate::auto_jobs::finish_owner(self, "characters", outcome.is_ok(), 1);
                } else {
                    crate::auto_jobs::character_item(self, outcome.is_ok());
                }
                if let Err(error) = outcome {
                    let stopped = stop.load(Ordering::Acquire);
                    let retry = stopped || job.attempts < 3;
                    let error_text = error.to_string();
                    let c = self.connection()?;
                    // The claim token also fences restore/library-switch races.
                    c.execute("UPDATE character_autotag_jobs SET state=?3,claim_id=NULL,error=?4,review_state=?5,retry_at=?6
                        WHERE asset_id=?1 AND claim_id=?2",params![job.asset_id,job.claim_id,if retry{"pending"}else{"failed"},error_text,
                        if retry{"unresolved"}else{"failed"},chrono::Utc::now().timestamp()+if stopped{0}else{job.attempts*2}])?;
                    drop(c);
                    if !retry {
                        self.fail_reference_refresh_item(&job, &error_text)?;
                    }
                }
                {
                    let mut e = self
                        .character_incremental
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    e.active = None;
                    e.active_series_name = None;
                    e.active_target_name = None;
                    e.active_target_index = 0;
                    e.active_reconsideration = false;
                    e.active_cause = None;
                }
                Ok(true)
            })();
            {
                let mut e = self
                    .character_incremental
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                e.turns += 1;
                e.idle_turns += u64::from(!matches!(attempt, Ok(true)));
            }
            if (manual || crate::auto_jobs::stopped(self, "characters"))
                && !matches!(attempt, Ok(true))
            {
                crate::auto_jobs::finish_characters(self, attempt.is_ok());
            }
            if matches!(attempt, Ok(false))
                && self.character_worker_pool.release_if_idle(WORKER_IDLE_RELEASE)
            {
                // Both caches are rebuilt lazily by the next eligible analysis.
                let mut engine = self
                    .character_incremental
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                engine.prepared_references = None;
                engine.training = None;
            }
            let deadline = match attempt {
                Ok(true) => continue,
                Err(error) => {
                    self.character_incremental
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .error = Some(error.to_string());
                    Instant::now() + RECHECK
                }
                // A turn that changed queue rows without progress (a superseded history
                // request, for example) may have exposed the next item: re-check soon.
                Ok(false) if OWNER_WROTE.with(Cell::get) => Instant::now() + RECHECK,
                Ok(false) => {
                    let safety = Instant::now() + IDLE_SAFETY_TIMEOUT;
                    match self.next_character_retry() {
                        Ok(Some(due)) => due.min(safety),
                        Ok(None) => safety,
                        Err(_) => Instant::now() + RECHECK,
                    }
                }
            };
            // Work skipped for the launch grace is retried when it ends, not at the safety timeout.
            let deadline = match crate::workload::startup_background_remaining() {
                Some(left) => deadline.min(Instant::now() + left),
                None => deadline,
            };
            wake.wait(seen, deadline, interrupted(restricted));
        }
    }
    /// When the earliest eligible pending job becomes claimable, including already-due work.
    fn next_character_retry(&self) -> Result<Option<Instant>> {
        self.next_character_retry_at(
            crate::workload::is_restricted(),
            chrono::Utc::now().timestamp_millis(),
        )
    }
    fn next_character_retry_at(&self, restricted: bool, now_ms: i64) -> Result<Option<Instant>> {
        let c = self.connection()?;
        let next: Option<i64> = c.query_row(
            &format!("SELECT MIN(retry_at) FROM character_autotag_jobs j
             WHERE state='pending'
               AND NOT EXISTS(SELECT 1 FROM character_autotag_control WHERE singleton=1 AND paused=1)
               AND (?1 = 0 OR cause NOT IN ('reconsideration', 'manual_scan'))
               AND (cause<>'reconsideration' OR NOT EXISTS(
                   SELECT 1 FROM character_autotag_control
                   WHERE singleton=1 AND reference_refresh_paused=1
               ))
               AND {}", super::character_scope::JOB_SCOPE_ALLOWED_SQL),
            [restricted],
            |row| row.get(0),
        )?;
        let scoring: Option<i64> = if restricted {
            None
        } else {
            c.query_row(
                "SELECT MIN(retry_at) FROM character_shadow_jobs
                 WHERE attempts>0 AND retry_at>?1 AND EXISTS(SELECT 1 FROM character_autotag_control
                   WHERE singleton=1 AND paused=0 AND reference_refresh_paused=0)",
                [now_ms / 1000],
                |r| r.get(0),
            )?
        };
        Ok(next.into_iter().chain(scoring).min().map(|at| {
            let wait_ms = at.saturating_mul(1000).saturating_sub(now_ms).max(0);
            Instant::now() + Duration::from_millis(wait_ms as u64)
        }))
    }
    fn compare_incremental_asset(
        &self,
        job: &Job,
        config: &RuntimeConfig,
        stop: Arc<AtomicBool>,
    ) -> Result<()> {
        // Power saving defers S36 work but must not disable its durable handoff.
        let queue_scoring = config.shadow_model.is_some();
        let mut lightweight;
        let config = if crate::workload::is_restricted() {
            lightweight = config.clone();
            lightweight.augmentation_model = None;
            lightweight.shadow_model = None;
            &lightweight
        } else {
            config
        };
        let total_started = Instant::now();
        // Empty rosters require no model process and still get a durable checkpoint.
        let initial = {
            let c = self.connection()?;
            self.character_autotag_context(&c, job, "awaiting-runtime")?
        };
        if initial.targets.is_empty() {
            let mut c = self.connection()?;
            let tx = c.transaction()?;
            if stop.load(Ordering::Acquire) {
                return Err(Error::Stale);
            }
            self.publish_character_autotag(
                &tx,
                job,
                &initial,
                &[],
                ReviewState::AwaitingCandidates,
                &json!([]),
            )?;
            if queue_scoring
                && !super::character_shadow::provisional::for_asset(&tx, &job.asset_id)?.is_empty()
            {
                let pending = super::character_shadow::observe(&tx, job, &[])?;
                shadow_queue::enqueue(&tx, &pending, Some(job.generation))?;
            }
            self.apply_active_import(&tx, &job.asset_id)?;
            self.complete_reference_refresh_item(&tx, job, &BTreeSet::new(), false, true)?;
            tx.commit()?;
            return Ok(());
        }
        let cache = self.root.join(".cache/characters");
        let ready =
            self.character_worker_pool
                .with(config, &cache, stop.clone(), false, |_, ready| {
                    Ok(ready.clone())
                })?;
        let runtime = ready["runtimeFingerprint"]
            .as_str()
            .filter(|s| s.len() == 64)
            .ok_or_else(|| Error::Worker("분석 환경 식별자 오류".into()))?;
        let (context, reference_paths, decision_sequence) = {
            let c = self.connection()?;
            let context = self.character_autotag_context(&c, job, runtime)?;
            let mut paths = BTreeMap::new();
            for target in &context.targets {
                for reference in target.usable_references() {
                    let id = reference.asset_id.as_ref().ok_or(Error::Stale)?;
                    let (hash, path) = super::characters::scoped_image(
                        &c,
                        target
                            .series_classification_id
                            .as_deref()
                            .ok_or(Error::Stale)?,
                        id,
                    )?;
                    if hash != reference.asset_hash {
                        return Err(Error::Stale);
                    }
                    paths.insert(id.clone(), (hash, path));
                }
            }
            let sequence:i64=c.query_row("SELECT COALESCE(MAX(sequence),0) FROM character_decisions WHERE source_asset_id=?1",[&job.asset_id],|r|r.get(0))?;
            (context, paths, sequence)
        };
        if context.targets.is_empty() {
            return Err(Error::Stale);
        }
        let series_name = {
            let c = self.connection()?;
            active_scope_name(&c, job, &context)?
        };
        {
            let mut e = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            e.active_series_name = series_name;
            e.total = context.targets.len();
            e.compared = 0;
        }
        let query_started = Instant::now();
        let query = Source::capture(self, &job.relative_path, &job.content_hash)?;
        let query_capture = query_started.elapsed();
        let reference_started = Instant::now();
        let (prepared, references_reused) = self.prepare_incremental_references(
            prepared_key(&context, &reference_paths, runtime)?,
            &reference_paths,
            &stop,
        )?;
        let reference_prepare = reference_started.elapsed();
        let reference_targets = context
            .targets
            .iter()
            .filter(|target| {
                target
                    .usable_references()
                    .any(|reference| reference.asset_hash == job.content_hash)
            })
            .map(|target| target.id.clone())
            .collect::<BTreeSet<_>>();
        let refresh_reuse = {
            let connection = self.connection()?;
            let mut values = BTreeMap::new();
            for target in &context.targets {
                let hashes = target
                    .usable_references()
                    .map(|reference| reference.asset_hash.clone())
                    .collect::<Vec<_>>();
                if let Some(evidence) = self.reference_refresh_evidence_reuse(
                    &connection,
                    job,
                    target,
                    runtime,
                    &hashes,
                )? {
                    values.insert(target.id.clone(), evidence);
                }
            }
            values
        };
        let mut worker_prepare = Duration::ZERO;
        let mut cached_compare = Duration::ZERO;
        let (predictions, refresh_delta_targets)=self.character_worker_pool.with(config,&cache,stop.clone(),false,|worker,worker_ready| {
            if worker_ready["runtimeFingerprint"]!=runtime {return Err(Error::Stale);}
            worker.send(&json!({"type":"load_query","assetId":job.asset_id,"hash":job.content_hash,"path":query.path()}))?;
            let loaded=worker.receive()?;
            if loaded["type"]!="query_loaded" || loaded["assetId"]!=job.asset_id || loaded["contentHash"]!=job.content_hash {return Err(Error::Worker("이미지 특징을 불러오지 못했습니다.".into()));}
            let mut predictions=Vec::new();
            let mut refresh_delta_targets=BTreeSet::new();
            for (index, target) in context.targets.iter().enumerate() {
                {
                    let mut e = self.character_incremental.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    e.active_target_name = Some(target.display_name.clone());
                    e.active_target_index = index + 1;
                }
                let refs=target.usable_references().map(|r|{
                    let id=r.asset_id.as_ref().ok_or(Error::Stale)?;
                    Ok(json!({"assetId":id,"hash":r.asset_hash,"region":r.region,"path":prepared.sources.get(id).ok_or(Error::Stale)?.path()}))
                }).collect::<Result<Vec<_>>>()?;
                let hashes=refs.iter().map(|r|r["hash"].as_str().map(str::to_owned).ok_or(Error::Stale)).collect::<Result<Vec<_>>>()?;
                let compare_started = Instant::now();
                let result = if let Some(reuse) = refresh_reuse.get(&target.id) {
                    match reuse {
                        super::character_reference_refresh::ReferenceRefreshEvidenceReuse::Exact(old) => old.clone(),
                        super::character_reference_refresh::ReferenceRefreshEvidenceReuse::Delta(old) => {
                            let old_count = old["referenceHashes"].as_array().map_or(0, Vec::len);
                            if old_count >= refs.len() {
                                return Err(Error::Stale);
                            }
                            match worker.compare_delta(&job.asset_id, &job.content_hash, old, &refs[old_count..]) {
                                Ok(result) => {
                                    refresh_delta_targets.insert(target.id.clone());
                                    result
                                }
                                Err(_) => {
                                    let prepare_started = Instant::now();
                                    worker.send(&json!({"type":"prepare","references":refs}))?;
                                    let prepared=worker.receive()?;
                                    worker_prepare += prepare_started.elapsed();
                                    if prepared["type"]!="prepared" || prepared["referenceHashes"]!=json!(hashes) {return Err(Error::Worker("기준 이미지 준비 실패".into()));}
                                    worker.send(&json!({"type":"compare_query","assetId":job.asset_id,"hash":job.content_hash}))?;
                                    worker.receive()?
                                }
                            }
                        }
                    }
                } else {
                    let prepare_started = Instant::now();
                    worker.send(&json!({"type":"prepare","references":refs}))?;
                    let prepared=worker.receive()?;
                    worker_prepare += prepare_started.elapsed();
                    if prepared["type"]!="prepared" || prepared["referenceHashes"]!=json!(hashes) {return Err(Error::Worker("기준 이미지 준비 실패".into()));}
                    worker.send(&json!({"type":"compare_query","assetId":job.asset_id,"hash":job.content_hash}))?;
                    worker.receive()?
                };
                cached_compare += compare_started.elapsed();
                if result["type"]!="result" || result["assetId"]!=job.asset_id || result["contentHash"]!=job.content_hash
                    || result["referenceHashes"]!=json!(hashes) || result["baselineFingerprint"]!=BASELINE
                    || !result["passed"].is_boolean() || !result["distance"].as_f64().is_some_and(|v|v.is_finite()) {
                    return Err(Error::Worker("캐릭터 비교 응답 검증 실패".into()));
                }
                predictions.push(Prediction{target_id:target.id.clone(),result:ScanResult{asset_id:job.asset_id.clone(),content_hash:job.content_hash.clone(),
                    state:if result["passed"]==true{"recommended"}else{"unmatched"}.into(),evidence:Some(result),error:None}});
                self.character_incremental.lock().unwrap_or_else(std::sync::PoisonError::into_inner).compared=predictions.len();
            }
            Ok((predictions, refresh_delta_targets))
        })?;
        // Borrow separately: an optional worker failure resets the child but
        // cannot discard the already completed native comparisons.
        let augmentation = if !crate::workload::is_restricted()
            && ready["visualModel"] != "s36"
            && config.augmentation_model.is_some()
            && ready["augmentationAvailable"] == true
        {
            self.compare_character_augmentation(
                job,
                config,
                stop.clone(),
                &context,
                &query,
                &predictions,
                &reference_targets,
            )
            .ok()
            .flatten()
        } else {
            None
        };
        let verification_started = Instant::now();
        query.verify(self)?;
        self.check_incremental_references(&prepared)?;
        let source_verification = verification_started.elapsed();
        let mut c = self.connection()?;
        let tx = c.transaction()?;
        if stop.load(Ordering::Acquire) {
            return Err(Error::Stale);
        }
        query.check_identity(self)?;
        self.check_incremental_references(&prepared)?;
        let current: i64 = tx.query_row(
            "SELECT COALESCE(MAX(sequence),0) FROM character_decisions WHERE source_asset_id=?1",
            [&job.asset_id],
            |r| r.get(0),
        )?;
        if current != decision_sequence {
            return Err(Error::Stale);
        }
        let extra = augmentation.as_ref().filter(|a| {
            self.character_training_snapshot(&tx, &context)
                .is_ok_and(|s| s.id == a.snapshot_id)
                && super::character_training::query_identity(&tx, &job.asset_id)
                    .is_ok_and(|identity| identity == a.query_identity)
                && a.sources
                    .values()
                    .all(|source| source.check_identity(self).is_ok())
        });
        // Reference comparisons provide crops and review evidence only. Never feed
        // S36 distances to the retired automatic thresholds, even on power saving.
        let learning = super::character_shadow_review::LearningTargets::of(
            context.targets.iter().map(|t| t.id.clone()),
        );
        self.finalize_incremental_augmented(
            &tx,
            job,
            &context,
            &predictions,
            &reference_targets,
            &refresh_delta_targets,
            extra.map(|a| &a.response),
            &learning,
        )?;
        if let Some(a) = extra {
            for source in a.sources.values() {
                source.check_identity(self)?;
            }
        }
        query.check_identity(self)?;
        self.check_incremental_references(&prepared)?;
        if stop.load(Ordering::Acquire) {
            return Err(Error::Stale);
        }
        // Detection can finish after a manual assignment was processed.
        tx.execute(
            "INSERT INTO character_reference_reinforcement_queue(target_id)
             SELECT t.id FROM character_relations r JOIN character_targets t ON t.id=r.target_id
             JOIN character_decisions d ON d.sequence=r.sequence AND d.origin='manual'
             WHERE r.asset_id=?1 AND t.role='character' AND t.manual_only=1 AND t.enabled=1
             ON CONFLICT(target_id) DO UPDATE SET requested=requested+1,retry_at=0",
            [&job.asset_id],
        )?;
        if queue_scoring {
            let pending = super::character_shadow::observe(&tx, job, &predictions)?;
            shadow_queue::enqueue(&tx, &pending, Some(job.generation))?;
        }
        tx.commit()?;
        if std::env::var_os("LAKOMICS_CHARACTER_PROFILE").as_deref()
            == Some(std::ffi::OsStr::new("1"))
        {
            eprintln!(
                "{}",
                json!({"characterIncrementalProfile": {
                    "assetId": job.asset_id,
                    "queryCaptureMs": query_capture.as_secs_f64() * 1000.0,
                    "referencePrepareMs": reference_prepare.as_secs_f64() * 1000.0,
                    "referencesReused": references_reused,
                    "workerPrepareMs": worker_prepare.as_secs_f64() * 1000.0,
                    "cachedCompareMs": cached_compare.as_secs_f64() * 1000.0,
                    "sourceVerificationMs": source_verification.as_secs_f64() * 1000.0,
                    "totalMs": total_started.elapsed().as_secs_f64() * 1000.0
                }})
            );
        }
        Ok(())
    }
    fn compare_character_augmentation(
        &self,
        job: &Job,
        config: &RuntimeConfig,
        stop: Arc<AtomicBool>,
        context: &Context,
        query: &Source,
        predictions: &[Prediction],
        reference_targets: &BTreeSet<String>,
    ) -> Result<Option<AugmentationResult>> {
        let (snapshot, query_identity, prior) = {
            let mut c = self.connection()?;
            let tx = c.transaction()?;
            let identity = super::character_training::query_identity(&tx, &job.asset_id)?;

            let mut prior = BTreeMap::new();
            let rows = tx.prepare("SELECT target_id,decision FROM character_decisions WHERE source_asset_id=?1 ORDER BY sequence DESC")?
                .query_map([&job.asset_id], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?)))?
                .collect::<std::result::Result<Vec<_>,_>>()?;
            for (target, decision) in rows {
                prior.entry(target).or_insert(decision);
            }
            let snapshot = self.character_training_snapshot(&tx, context)?;
            (snapshot, identity, prior)
        };
        let (native, _) =
            super::character_augmentation::native_selection(predictions, &prior, reference_targets);
        let native_ids = native
            .iter()
            .map(|p| p.target_id.clone())
            .chain(
                prior
                    .iter()
                    .filter(|(_, decision)| decision.as_str() == "accepted")
                    .map(|(id, _)| id.clone()),
            )
            .collect::<BTreeSet<_>>();
        if !predictions.iter().any(|p| {
            !native_ids.contains(&p.target_id)
                && !prior.contains_key(&p.target_id)
                && !reference_targets.contains(&p.target_id)
                && p.result
                    .evidence
                    .as_ref()
                    .is_some_and(|e| e["wholeFallback"] == false)
        }) {
            return Ok(None);
        }
        if stop.load(Ordering::Acquire) {
            return Err(Error::Stale);
        }
        let sources = {
            let mut engine = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if engine
                .training
                .as_ref()
                .is_none_or(|training| training.snapshot_id != snapshot.id)
            {
                engine.training = Some(AugmentationTraining {
                    context: Context {
                        hash: context.hash.clone(),
                        runtime: context.runtime.clone(),
                        scope: context.scope.clone(),
                        targets: context.targets.clone(),
                    },
                    snapshot_id: snapshot.id.clone(),
                    body: snapshot.value.clone(),
                    paths: snapshot.sources,
                    sources: Arc::new(BTreeMap::new()),
                    bytes: 0,
                    ready: false,
                });
            }
            let training = engine.training.as_ref().ok_or(Error::Stale)?;
            if !training.ready {
                return Ok(None);
            }
            training.sources.clone()
        };
        for source in sources.values() {
            if let Err(error) = source.check_identity(self) {
                self.character_incremental
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .training = None;
                return Err(error);
            }
        }
        let Some(worker_identity) =
            super::character_augmentation::query_identity(&query_identity, query)?
        else {
            return Ok(None);
        };
        query.check_identity(self)?;
        if stop.load(Ordering::Acquire) {
            return Err(Error::Stale);
        }
        let file = training_file(snapshot.value, &sources)?;
        let cache = self.root.join(".cache/characters");
        let result = self.character_worker_pool.with(config, &cache, stop, false, |worker, ready| {
            if ready["runtimeFingerprint"] != context.runtime || ready["augmentationAvailable"] != true { return Ok(None); }
            worker.send(&json!({"type":"augmentation_prepare","snapshotId":snapshot.id,"snapshotPath":file.path()}))?;
            let response = worker.receive()?;
            if response["type"] != "augmentation_prepared" || response["snapshotId"] != snapshot.id { return Err(Error::Stale); }
            if response["state"] == "building" {
                // A worker restart lost the head, not the native result. Rebuild only when idle.
                if let Some(training) = self.character_incremental.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner).training.as_mut()
                    .filter(|training| training.snapshot_id == snapshot.id) {
                    training.ready = false;
                }
                return Ok(None);
            }
            if response["state"] != "ready" || !super::character_augmentation::is_hash(&response["modelId"]) { return Err(Error::Stale); }
            let model_id = response["modelId"].clone();
            // The pool may have serviced a manual request since native comparison.
            worker.send(&json!({"type":"load_query","assetId":job.asset_id,"hash":job.content_hash,"path":query.path()}))?;
            let loaded = worker.receive()?;
            if loaded["type"] != "query_loaded" || loaded["assetId"] != job.asset_id || loaded["contentHash"] != job.content_hash { return Err(Error::Stale); }
            let bundle = predictions.iter().map(|p| (p.target_id.clone(), p.result.evidence.clone().unwrap_or(Value::Null))).collect::<BTreeMap<_,_>>();
            worker.send(&json!({"type":"augment_query","snapshotId":snapshot.id,"assetId":job.asset_id,"hash":job.content_hash,"path":query.path(),
                "queryIdentity":worker_identity,"nativeAccepted":native_ids,"bundle":bundle}))?;
            let response = worker.receive()?;
            if response["type"] != "augmentation_result" || response["snapshotId"] != snapshot.id || response["modelId"] != model_id { return Err(Error::Stale); }
            Ok((response["state"] == "ready").then_some(response))
        })?;
        for source in sources.values() {
            source.check_identity(self)?;
        }
        Ok(result.map(|response| AugmentationResult {
            snapshot_id: snapshot.id,
            sources,
            query_identity,
            response,
        }))
    }

    fn advance_character_shadow(
        &self,
        config: &RuntimeConfig,
        stop: Arc<AtomicBool>,
    ) -> Result<bool> {
        if config.shadow_model.is_none() || crate::workload::is_restricted() {
            return Ok(false);
        }
        let next = {
            let c = self.connection()?;
            if !Self::augmentation_idle_allowed_on(&c, &stop)? {
                return Ok(false);
            }
            shadow_queue::next(&c)?
        };
        let Some(work) = next else {
            // Legacy repair is separate from the unbounded durable queue. Never
            // use a score-cache hit to acknowledge an unfinished placement.
            if !crate::workload::startup_background_ready() {
                return Ok(false);
            }
            let Some(pending) = self.s36_catch_up(config).unwrap_or_else(|error| {
                eprintln!("S36 legacy repair unavailable: {error}");
                None
            }) else {
                return Ok(false);
            };
            shadow_queue::enqueue(&*self.connection()?, &pending, None)?;
            return Ok(true);
        };
        if work.pending.outcomes.is_empty()
            && super::character_shadow::provisional::for_asset(
                &*self.connection()?,
                &work.pending.asset_id,
            )?
            .is_empty()
        {
            work.finish(&*self.connection()?)?;
            return Ok(true);
        }
        let mut activity = crate::activities::Job::start(
            "character-shadow",
            "character_shadow",
            "학습 인식 점수",
            Some("character"),
        );
        let counts = shadow_queue::counts(&*self.connection()?)?;
        activity.progress(0, None, Some(counts.detail()));
        let result = self.score_character_shadow(&work, config, stop.clone());
        if let Err(error) = &result {
            if !crate::workload::is_restricted() && self.augmentation_idle_allowed(&stop)? {
                work.retry(&*self.connection()?, error)?;
                eprintln!("S36 scoring deferred for retry: {error}");
            }
            activity.defer(None);
        } else if counts.remaining > 1 {
            activity.defer(None);
        } else {
            activity.complete(&result);
        }
        Ok(true)
    }

    /// One recently completed image of a series with a character 학습 인식 places that has no
    /// score under the current policy. Each asset is checked at most once per queue run.
    fn s36_catch_up(
        &self,
        config: &RuntimeConfig,
    ) -> Result<Option<super::character_shadow::Pending>> {
        let version = serde_json::from_slice::<Value>(&std::fs::read(
            config.script.with_file_name("s36_policy.json"),
        )?)?["version"]
            .as_str()
            .ok_or(Error::Stale)?
            .to_string();
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(14)).to_rfc3339();
        // Each database step below borrows the library briefly: the learning overview and the
        // reference checks take seconds after a start, and one long hold queued Home's reads.
        let mut recent = {
            let c = self.connection()?;
            let recent = c
                .prepare(
                    "SELECT j.asset_id FROM character_autotag_jobs j
                     WHERE j.state='completed' AND j.updated_at>=?1
                       AND NOT EXISTS(SELECT 1 FROM character_shadow_jobs q WHERE q.asset_id=j.asset_id)
                     ORDER BY j.updated_at DESC LIMIT 500",
                )?
                .query_map([&cutoff], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            recent
        };
        {
            let engine = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            recent.retain(|asset| !engine.s36_checked.contains(asset));
        }
        if recent.is_empty() {
            return Ok(None);
        }
        let cache_path = self.root.join(".cache/characters/s36_shadow.sqlite");
        #[cfg(test)]
        if cache_path.is_file() {
            self.character_wake.connection_opened();
        }
        let cache = cache_path
            .is_file()
            .then(|| {
                rusqlite::Connection::open_with_flags(
                    &cache_path,
                    rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
                        | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
                )
            })
            .transpose()?;
        // Who 학습 인식 places and in which series, worked out once and only when an
        // unscored image is found.
        let mut learning: Option<(
            super::character_shadow_review::LearningTargets,
            BTreeSet<String>,
        )> = None;
        for asset in recent {
            {
                let mut engine = self
                    .character_incremental
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if !engine.s36_checked.insert(asset.clone()) {
                    continue;
                }
            }
            // Most restart catch-up rows already have a score. Check the disposable
            // cache before resolving targets (which validates every reference original).
            let scored = match &cache {
                Some(cache) => cache
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM scores WHERE asset_id=?1 AND policy_version=?2)",
                        rusqlite::params![asset, version],
                        |r| r.get::<_, bool>(0),
                    )
                    .unwrap_or(false),
                None => false,
            };
            if scored {
                continue;
            }
            let overview = match learning.take() {
                Some(overview) => overview,
                None => self.learning_overview()?,
            };
            let (owned, owned_series) = learning.insert(overview);
            // Series without such a character occur in the same recent-job window. Resolve
            // their folder scope before loading reference rosters that cannot be scored here.
            let scope = {
                let c = self.connection()?;
                let scope = super::character_scope::resolve_character_scope(&c, &asset)?;
                scope
            };
            if owned.is_empty()
                || !scope.is_some_and(|scope| {
                    scope
                        .series_classification_ids
                        .iter()
                        .any(|series| owned_series.contains(series))
                })
            {
                continue;
            }
            let Some(pending) = self.character_shadow_candidate(&asset)? else {
                continue;
            };
            if !pending.outcomes.keys().any(|target| owned.owns(target)) {
                continue;
            }
            return Ok(Some(pending));
        }
        Ok(None)
    }

    pub(super) fn augmentation_idle_allowed(&self, stop: &AtomicBool) -> Result<bool> {
        Self::augmentation_idle_allowed_on(&*self.connection()?, stop)
    }

    fn augmentation_idle_allowed_on(c: &rusqlite::Connection, stop: &AtomicBool) -> Result<bool> {
        if stop.load(Ordering::Acquire) {
            return Ok(false);
        }
        Ok(c.query_row(
            &format!("SELECT NOT paused AND NOT reference_refresh_paused
                AND NOT EXISTS(SELECT 1 FROM character_autotag_jobs WHERE state='processing')
                AND NOT EXISTS(SELECT 1 FROM character_autotag_jobs j WHERE state='pending' AND {})
                AND NOT EXISTS(SELECT 1 FROM character_reference_refreshes WHERE state IN ('pending','running'))
             FROM character_autotag_control WHERE singleton=1", super::character_scope::JOB_SCOPE_ALLOWED_SQL), [], |row| row.get(0),
        )?)
    }

    /// One source capture or extraction per idle turn; no second worker or history requeue.
    fn advance_character_augmentation(
        &self,
        config: &RuntimeConfig,
        stop: Arc<AtomicBool>,
    ) -> Result<bool> {
        if config.augmentation_model.is_none()
            || self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .training
                .as_ref()
                .is_none_or(|training| training.ready)
            || !self.augmentation_idle_allowed(&stop)?
        {
            return Ok(false);
        }
        let mut training = {
            let mut engine = self
                .character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if engine
                .training
                .as_ref()
                .is_none_or(|training| training.ready)
            {
                return Ok(false);
            }
            engine.training.take().ok_or(Error::Stale)?
        };
        let mut activity = crate::activities::Job::start("character-augmentation", "character_augmentation", "보조 인식 준비", Some("character"));
        let result = (|| -> Result<bool> {
        // Invalid or failed optional preparation is dropped; a later eligible query can retry.
        let snapshot = {
            let mut connection = self.connection()?;
            let transaction = connection.transaction()?;
            self.character_training_snapshot(&transaction, &training.context)?
        };
        if snapshot.id != training.snapshot_id {
            return Ok(false);
        }
        let progressed = if let Some((id, (hash, path))) = training
            .paths
            .iter()
            .find(|(id, _)| !training.sources.contains_key(*id))
        {
            if !self.augmentation_idle_allowed(&stop)? {
                false
            } else {
                training.bytes = training
                    .bytes
                    .saturating_add(self.open_library_media(path)?.file.metadata()?.len());
                if training.bytes > 512 * 1024 * 1024 {
                    return Err(Error::Invalid("보완 학습 이미지 용량 한도를 넘었습니다."));
                }
                let source = Arc::new(Source::capture(self, path, hash)?);
                Arc::make_mut(&mut training.sources).insert(id.clone(), source);
                true
            }
        } else {
            for source in training.sources.values() {
                source.check_identity(self)?;
            }
            let file = training_file(training.body.clone(), &training.sources)?;
            let cache = self.root.join(".cache/characters");
            self.character_worker_pool.with(config, &cache, stop.clone(), false, |worker, ready| {
                // Recheck after waiting for a manual request to release the shared worker.
                if !self.augmentation_idle_allowed(&stop)? { return Ok(false); }
                if ready["runtimeFingerprint"] != training.context.runtime || ready["augmentationAvailable"] != true {
                    return Err(Error::Stale);
                }
                worker.send(&json!({"type":"augmentation_prepare","snapshotId":training.snapshot_id,"snapshotPath":file.path()}))?;
                let mut response = worker.receive()?;
                if response["type"] != "augmentation_prepared" || response["snapshotId"] != training.snapshot_id {
                    return Err(Error::Stale);
                }
                if response["state"] == "building" && self.augmentation_idle_allowed(&stop)? {
                    worker.send(&json!({"type":"augmentation_step","snapshotId":training.snapshot_id}))?;
                    response = worker.receive()?;
                }
                if response["type"] != "augmentation_prepared" || response["snapshotId"] != training.snapshot_id {
                    return Err(Error::Stale);
                }
                if response["state"] == "ready" && super::character_augmentation::is_hash(&response["modelId"]) {
                    training.ready = true;
                } else if response["state"] != "building" {
                    return Err(Error::Stale);
                }
                Ok(true)
            })?
        };
        if !stop.load(Ordering::Acquire) {
            self.character_incremental
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .training = Some(training);
        }
        Ok(progressed)
        })();
        let pending = self.character_incremental.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
            .training.as_ref().is_some_and(|training| !training.ready);
        if result.is_ok() && pending {
            activity.defer(if crate::workload::is_restricted() { Some("절약 모드".into()) } else { None });
        } else { activity.complete(&result); }
        result
    }

    fn prepare_incremental_references(
        &self,
        key: PreparedKey,
        reference_paths: &BTreeMap<String, (String, String)>,
        stop: &AtomicBool,
    ) -> Result<(Arc<PreparedReferences>, bool)> {
        let cached = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .prepared_references
            .as_ref()
            .filter(|prepared| prepared.key == key)
            .cloned();
        if let Some(prepared) = cached {
            if prepared.check_identity(self).is_ok() {
                return Ok((prepared, true));
            }
            self.invalidate_incremental_references(&prepared);
        }
        let mut sources = BTreeMap::new();
        for (id, (hash, path)) in reference_paths {
            if stop.load(Ordering::Acquire) {
                return Err(Error::Stale);
            }
            sources.insert(id.clone(), Arc::new(Source::capture(self, path, hash)?));
        }
        let prepared = Arc::new(PreparedReferences { key, sources });
        self.character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .prepared_references = Some(prepared.clone());
        Ok((prepared, false))
    }
    fn check_incremental_references(&self, prepared: &Arc<PreparedReferences>) -> Result<()> {
        if let Err(error) = prepared.check_identity(self) {
            self.invalidate_incremental_references(prepared);
            return Err(error);
        }
        Ok(())
    }
    fn invalidate_incremental_references(&self, prepared: &Arc<PreparedReferences>) {
        let mut engine = self
            .character_incremental
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if engine
            .prepared_references
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, prepared))
        {
            engine.prepared_references = None;
        }
    }
    #[cfg(test)]
    pub(super) fn finalize_incremental(
        &self,
        tx: &rusqlite::Transaction<'_>,
        job: &Job,
        context: &Context,
        predictions: &[Prediction],
        reference_targets: &BTreeSet<String>,
        refresh_delta_targets: &BTreeSet<String>,
    ) -> Result<()> {
        self.finalize_incremental_augmented(
            tx,
            job,
            context,
            predictions,
            reference_targets,
            refresh_delta_targets,
            None,
            &super::character_shadow_review::LearningTargets::default(),
        )
    }

    fn finalize_incremental_augmented(
        &self,
        tx: &rusqlite::Transaction<'_>,
        job: &Job,
        context: &Context,
        predictions: &[Prediction],
        reference_targets: &BTreeSet<String>,
        refresh_delta_targets: &BTreeSet<String>,
        augmentation: Option<&Value>,
        learning: &super::character_shadow_review::LearningTargets,
    ) -> Result<()> {
        // The primary worker reserves automatic placement for S36. It decides
        // them after scoring (see `character_shadow::publish_s36`).
        let selectable = predictions
            .iter()
            .filter(|p| !learning.owns(&p.target_id))
            .cloned()
            .collect::<Vec<_>>();
        let decisions=tx.prepare("SELECT target_id,decision,origin FROM character_decisions d WHERE source_asset_id=?1 AND NOT EXISTS(SELECT 1 FROM character_targets x WHERE x.id=d.target_id AND x.role='extras') ORDER BY sequence DESC")?
            .query_map([&job.asset_id],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?)))?.collect::<std::result::Result<Vec<_>,_>>()?;
        let mut latest = BTreeMap::new();
        for (id, decision, _) in &decisions {
            latest.entry(id.clone()).or_insert(decision.clone());
        }
        // Only agreement recommendations may proceed to the existing automatic rule.
        let blocked = tx.prepare("SELECT target_id FROM character_tagger_candidates WHERE asset_id=?1 AND asset_hash=?2
            AND NOT (reason='recommendation' AND pixai_score>=0.85)")?
            .query_map(params![job.asset_id,job.content_hash], |r| r.get::<_,String>(0))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        for id in blocked {
            latest.entry(id).or_insert_with(|| "cleared".into());
        }
        let (mut accepted, mut covered) = super::character_augmentation::native_selection(
            &selectable,
            &latest,
            reference_targets,
        );
        let boxes = predictions
            .first()
            .and_then(|p| p.result.evidence.as_ref())
            .and_then(|e| e["queryBoxes"].as_array())
            .cloned()
            .unwrap_or_default();
        let known = !reference_targets.is_empty()
            || latest
                .values()
                .any(|decision| decision.as_str() == "accepted");
        let native_ids = accepted
            .iter()
            .map(|p| p.target_id.clone())
            .chain(
                latest
                    .iter()
                    .filter(|(_, decision)| decision.as_str() == "accepted")
                    .map(|(id, _)| id.clone()),
            )
            .collect::<BTreeSet<_>>();
        let additions = augmentation
            .and_then(|response| {
                super::character_augmentation::additions(
                    response,
                    &selectable,
                    &native_ids,
                    &latest,
                    reference_targets,
                )
            })
            .unwrap_or_default();
        for p in &selectable {
            if let Some(regions) = additions.get(&p.target_id) {
                covered.extend(regions);
                accepted.push(p);
            }
        }
        let user_protected = super::character_scope::is_user_corrected(tx, &job.asset_id)?;
        // Only an explicit history search may revisit a manual Extras placement.
        let has_manual_accept = user_protected && super::character_scope::has_manual_membership(
            tx, &job.asset_id, job.cause != "reconsideration"
                || !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM character_reference_refresh_items
                     WHERE asset_id=?1 AND generation=?2 AND state='processing')",
                    params![job.asset_id, job.generation], |r| r.get::<_,bool>(0),
                )?,
        )?;
        let accepted_series: BTreeSet<&str> = accepted
            .iter()
            .filter_map(|p| {
                context
                    .targets
                    .iter()
                    .find(|t| t.id == p.target_id)
                    .and_then(|t| t.series_classification_id.as_deref())
            })
            .collect();
        // Keep the winning targets for human review, without filing the asset
        // or silently accepting characters from different series.
        let cross_series_crossover = accepted_series.len() > 1;
        let pending = if cross_series_crossover {
            std::mem::take(&mut accepted)
        } else {
            Vec::new()
        };
        if has_manual_accept || cross_series_crossover {
            accepted.clear();
            covered.clear();
        }
        let unresolved = boxes
            .iter()
            .filter(|b| box_array(b).is_none_or(|r| !covered.iter().any(|c| same_person(&r, c))))
            .cloned()
            .collect::<Vec<_>>();
        let resolved = !cross_series_crossover
            && ((known && boxes.len() == 1) || (!boxes.is_empty() && unresolved.is_empty()));
        let review = if cross_series_crossover {
            ReviewState::Crossover(pending.iter().map(|p| p.target_id.clone()).collect())
        } else if resolved {
            ReviewState::Resolved
        } else if known || !accepted.is_empty() {
            ReviewState::PartiallyResolved
        } else {
            ReviewState::Unresolved
        };
        let evidence_id = self.publish_character_autotag(
            tx,
            job,
            context,
            predictions,
            review,
            &json!(unresolved),
        )?;
        for p in &accepted {
            let target = context
                .targets
                .iter()
                .find(|t| t.id == p.target_id)
                .ok_or(Error::Stale)?;
            let mut evidence = p.result.evidence.clone().ok_or(Error::Stale)?;
            evidence["learnedReferences"] =
                json!(target.usable_learned_references().collect::<Vec<_>>());
            evidence["automaticScope"] = json!(true);
            if additions.contains_key(&p.target_id) {
                evidence["augmentation"] = augmentation.cloned().unwrap_or(Value::Null);
            }
            let snapshot = json!({"scanId":evidence_id,"runtimeFingerprint":context.runtime,"prediction":evidence,"references":target.usable_references().collect::<Vec<_>>()});
            tx.execute("INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,baseline_fingerprint,reference_snapshot,origin,created_at)
                VALUES(?1,?2,?2,?3,'accepted',?4,?5,?6,'automatic',?7)",params![target.id,job.asset_id,job.content_hash,target.fingerprint,context.runtime,serde_json::to_string(&snapshot)?,chrono::Utc::now().to_rfc3339()])?;
        }
        let user_protected = match job.classification_ids.as_slice() {
            [folder] => super::character_scope::placement_protected(tx, &job.asset_id, folder)?,
            _ => user_protected,
        };
        let active = accepted.is_empty() && !known && !user_protected && !cross_series_crossover
            && self.apply_active_import(tx, &job.asset_id)?;
        if !active {
            self.apply_v2_auto_routing(
                tx,
                job,
                context,
                predictions,
                &accepted,
                &accepted_series,
                known,
                cross_series_crossover,
                user_protected,
            )?;
        }
        self.complete_reference_refresh_item(tx, job, refresh_delta_targets, true, true)?;
        tx.execute("UPDATE character_autotag_control SET completed=completed+1,confirmed=confirmed+?1 WHERE singleton=1",[accepted.len() as i64])?;
        // The UI refreshes only these series' galleries and counts for this result. Callers
        // hold the database lock until commit, so a refresh started now reads the committed rows.
        self.character_changes.series_analysed(
            context
                .targets
                .iter()
                .filter_map(|target| target.series_classification_id.as_deref()),
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_v2_auto_routing(
        &self,
        tx: &rusqlite::Transaction<'_>,
        job: &Job,
        context: &Context,
        predictions: &[Prediction],
        accepted: &[&Prediction],
        accepted_series: &BTreeSet<&str>,
        known: bool,
        cross_series_crossover: bool,
        user_protected: bool,
    ) -> Result<()> {
        if user_protected || cross_series_crossover {
            return Ok(());
        }
        let [current_folder] = job.classification_ids.as_slice() else {
            return Ok(());
        };
        // 1. Broad-folder single-series match -> move asset to the matched series folder
        //    and preserve its original save folder in `initial_classification_id`.
        if !accepted.is_empty() && accepted_series.len() == 1 {
            let target_series = *accepted_series.iter().next().unwrap();
            if super::character_scope::nearest_registered_series(tx, current_folder)?.is_none()
                && !super::character_scope::series_dismissed(tx, &job.asset_id, target_series)?
                && Self::auto_move_asset_classification_in(
                    tx,
                    &job.asset_id,
                    current_folder,
                    target_series,
                )?
            {
                tx.execute(
                    "UPDATE character_autotag_jobs SET classification_ids=?2 WHERE asset_id=?1",
                    params![job.asset_id, serde_json::to_string(&[target_series])?],
                )?;
                super::character_scope::record_auto_move(
                    tx,
                    &job.asset_id,
                    current_folder,
                    super::character_scope::ASSIGNMENT_MANUAL,
                )?;
            }
            return Ok(());
        }
        // 2. Normal unmatched: no automatic match, no active review-queue item in
        //    `attention.rs` (`character_tagger_pending` / `character_member_pending`),
        //    no strong automatic-threshold candidate held for arbitration/S36, and
        //    every candidate completed normally without error/fallback/0-target
        //    -> route to the series' 미등록 bucket or broad-folder fallback series' 미등록 bucket.
        let normal_completion = !predictions.is_empty()
            && predictions.iter().all(|p| {
                p.result.error.is_none()
                    && matches!(p.result.state.as_str(), "unmatched" | "recommended")
                    && p.result
                        .evidence
                        .as_ref()
                        .and_then(|e| e["wholeFallback"].as_bool())
                        != Some(true)
            });
        let has_strong_automatic_candidate = predictions.iter().any(|p| {
            p.result.state == "recommended"
                && super::character_scan::automatic_evidence_regions(p.result.evidence.as_ref())
                    .is_some_and(|regions| !regions.is_empty())
        });
        if !accepted.is_empty()
            || known
            || context.targets.is_empty()
            || !normal_completion
            || has_strong_automatic_candidate
        {
            return Ok(());
        }
        let in_attention_review_queue: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=?1)
                 OR EXISTS(SELECT 1 FROM character_member_pending WHERE asset_id=?1)",
            [&job.asset_id],
            |r| r.get(0),
        )?;
        if in_attention_review_queue {
            return Ok(());
        }
        let already_in_extras: bool = tx.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM character_relations r
                JOIN character_targets t ON t.id = r.target_id
                WHERE r.asset_id = ?1 AND t.role = 'extras'
             )",
            [&job.asset_id],
            |r| r.get(0),
        )?;
        if already_in_extras {
            return Ok(());
        }
        let destination_series =
            if let Some(series_id) = super::character_scope::nearest_registered_series(tx, current_folder)? {
                super::character_scope::set_assignment_source(
                    tx,
                    &job.asset_id,
                    super::character_scope::ASSIGNMENT_AUTO_UNMATCHED,
                )?;
                series_id
            } else if let Some(fallback_series_id) =
                super::character_scope::broad_folder_fallback_in(tx, current_folder)?
            {
                // The claim was revalidated at publication. A previously configured
                // series may now be outside this folder, opted out or excluded.
                if !context.scope["registeredSeriesIds"].as_array().is_some_and(|ids| {
                    ids.iter().any(|id| id.as_str() == Some(fallback_series_id.as_str()))
                }) || super::character_scope::series_dismissed(
                    tx,
                    &job.asset_id,
                    &fallback_series_id,
                )? {
                    return Ok(());
                }
                if !Self::auto_move_asset_classification_in(
                    tx,
                    &job.asset_id,
                    current_folder,
                    &fallback_series_id,
                )? {
                    return Err(Error::Stale);
                }
                tx.execute(
                    "UPDATE character_autotag_jobs SET classification_ids=?2 WHERE asset_id=?1",
                    params![job.asset_id, serde_json::to_string(&[&fallback_series_id])?],
                )?;
                super::character_scope::record_auto_move(
                    tx,
                    &job.asset_id,
                    current_folder,
                    super::character_scope::ASSIGNMENT_AUTO_UNMATCHED,
                )?;
                fallback_series_id
            } else {
                return Ok(());
            };
        self.file_unmatched(tx, &destination_series, &job.asset_id, &job.content_hash)?;
        self.character_changes
            .series_analysed([destination_series.as_str()]);
        Ok(())
    }

    pub(super) fn file_unmatched(
        &self,
        tx: &rusqlite::Transaction<'_>,
        series: &str,
        asset: &str,
        hash: &str,
    ) -> Result<()> {
        // Propagate failure so the folder move and its sync intent roll back too.
        let extras_id = super::character_extras::ensure_extras_in(tx, series, None)?;
        tx.execute(
            "INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,baseline_fingerprint,reference_snapshot,origin,created_at)
             VALUES(?1,?2,?2,?3,'accepted','auto-unmatched',NULL,'{\"reason\":\"auto_unmatched\"}','automatic',?4)",
            params![
                extras_id,
                asset,
                hash,
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(())
    }
}
fn active_scope_name(
    connection: &rusqlite::Connection,
    job: &Job,
    context: &Context,
) -> Result<Option<String>> {
    let series_ids = context
        .targets
        .iter()
        .filter_map(|target| target.series_classification_id.as_deref())
        .collect::<BTreeSet<_>>();
    if series_ids.len() == 1 {
        let series_id = *series_ids.first().ok_or(Error::Stale)?;
        return Ok(connection
            .query_row(
                "SELECT name FROM classification_entries WHERE id=?1",
                [series_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?);
    }
    if series_ids.is_empty() {
        return Ok(None);
    }
    let scope_name = if job.classification_ids.len() == 1 {
        connection
            .query_row(
                "SELECT name FROM classification_entries WHERE id=?1",
                [&job.classification_ids[0]],
                |row| row.get::<_, String>(0),
            )
            .optional()?
    } else {
        None
    };
    Ok(Some(scope_name.map_or_else(
        || "여러 시리즈".into(),
        |name| format!("{name} · 여러 시리즈"),
    )))
}

fn prepared_key(
    context: &Context,
    reference_paths: &BTreeMap<String, (String, String)>,
    runtime: &str,
) -> Result<PreparedKey> {
    let targets = context
        .targets
        .iter()
        .map(|target| {
            let references = target
                .usable_references()
                .map(|reference| {
                    let id = reference.asset_id.as_ref().ok_or(Error::Stale)?;
                    let (hash, path) = reference_paths.get(id).ok_or(Error::Stale)?;
                    if hash != &reference.asset_hash {
                        return Err(Error::Stale);
                    }
                    Ok((id.clone(), hash.clone(), path.clone()))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok((target.id.clone(), target.fingerprint.clone(), references))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(PreparedKey {
        runtime: runtime.into(),
        targets,
    })
}
fn box_array(value: &Value) -> Option<[f64; 4]> {
    let b = value.as_array()?;
    if b.len() != 4 {
        return None;
    }
    let r = [
        b[0].as_f64()?,
        b[1].as_f64()?,
        b[2].as_f64()?,
        b[3].as_f64()?,
    ];
    (r.iter().all(|n| n.is_finite()) && r[2] > r[0] && r[3] > r[1]).then_some(r)
}

#[cfg(test)]
#[path = "character_incremental_tests.rs"]
mod tests;
