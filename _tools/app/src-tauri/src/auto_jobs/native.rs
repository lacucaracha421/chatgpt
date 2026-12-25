//! PC job controls. The shared reservation owns all lifecycle and history
//! updates, including completions delegated to the long-lived character worker.
use super::*;
use crate::library::{collection_updates::CollectionUpdateStatus, MemoEditor};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/// What the window has to show after a pass. Each job keeps its own history.
#[derive(Debug, Default)]
pub struct Upkeep {
    pub backup_failed: bool,
    pub trash_failed: bool,
    pub deleted: u64,
}

/// A manual run or database optimization owns the job now. The next pass retries it.
fn attempt<T>(result: Result<T, LibraryError>) -> Result<Option<T>, ()> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(LibraryError::AutoJobBusy) => Ok(None),
        Err(_) => Err(()),
    }
}

/// Run short batches until nothing is due or the provider asks for a wait.
/// A batch that leaves as much work as before ends the pass.
fn batches(
    mut left: u64,
    pause: std::time::Duration,
    mut run: impl FnMut() -> Option<CollectionUpdateStatus>,
) {
    while left > 0 {
        let Some(status) = run() else { return };
        if status.busy || status.retry_at.is_some() || status.remaining >= left {
            return;
        }
        left = status.remaining;
        if left > 0 {
            std::thread::sleep(pause);
        }
    }
}

impl MemoEditor {
    /// The webview window requests the same two steps hourly. Both do nothing
    /// when today's backup exists and no Trash item has passed its retention.
    pub fn pc_upkeep(&self, settings: &Path, local: &Path) -> Upkeep {
        self.pc_job_setup(settings, local);
        let library = self.pc_library();
        let backup = attempt(library.ensure_daily_backup(chrono::Utc::now()));
        let trash = attempt(library.purge_expired_trash(chrono::Utc::now()));
        Upkeep {
            backup_failed: backup.is_err(),
            trash_failed: match &trash {
                Ok(done) => done
                    .as_ref()
                    .is_some_and(|r| !r.failed_asset_ids.is_empty()),
                Err(()) => true,
            },
            deleted: trash.ok().flatten().map_or(0, |r| r.deleted_count),
        }
    }

    /// Daily new-volume checks for works linked to MangaDex. The server checks
    /// Kakao and the wishlist. Each work keeps its own next check time, so an
    /// hourly call only asks about the works that are due.
    pub fn pc_release_checks(&self) {
        const PROVIDER: &str = "mangadex";
        let library = self.pc_library();
        if library.server_release_checks_enabled(PROVIDER) {
            return;
        }
        let Ok(status) = library.local_collection_update_status(PROVIDER) else {
            return;
        };
        let waiting = status
            .retry_at
            .as_deref()
            .and_then(|at| chrono::DateTime::parse_from_rfc3339(at).ok())
            .is_some_and(|at| at > chrono::Utc::now());
        if waiting {
            return;
        }
        batches(status.remaining, std::time::Duration::from_secs(1), || {
            if crate::workload::is_restricted() {
                return None;
            }
            library
                .run_collection_updates(PROVIDER, Ok(String::new()))
                .ok()
        });
    }

    /// Weekly game metadata, for a window that has been inactive. The cache
    /// keeps the week and the retry interval, so an early call does nothing.
    /// Paused while `LAUNCHBOX_AUTO` is false.
    pub fn pc_idle_launchbox(&self, settings: &Path, local: &Path) {
        if !LAUNCHBOX_AUTO {
            return;
        }
        self.pc_job_setup(settings, local);
        let library = self.pc_library();
        let Some(cache) = LAUNCHBOX_CACHE.get() else {
            return;
        };
        let now = chrono::Utc::now().timestamp_millis().max(0) as u64;
        if crate::workload::is_restricted()
            || !crate::library::launchbox::refresh_due(cache, now)
            || !read_db(library).is_ok_and(|db| {
                count(&db, "SELECT COUNT(*) FROM collections WHERE type='game'")
                    .is_some_and(|games| games > 0)
            })
        {
            return;
        }
        if let Ok(mut run) = Run::begin(library, "launchbox") {
            let result = crate::library::launchbox::refresh(cache, &AtomicBool::new(false));
            run.finish(result.is_ok(), None);
        }
    }

    /// Weekly removal of superseded character evidence. `idle` ends the pass when
    /// the user returns; the saved cursor continues it later.
    pub fn pc_idle_retention(&self, settings: &Path, local: &Path, idle: &AtomicBool) {
        self.pc_job_setup(settings, local);
        let library = self.pc_library();
        if crate::workload::is_restricted()
            || !crate::workload::launch_maintenance_ready()
            || !crate::workload::startup_background_ready()
            || !read_db(library)
                .is_ok_and(|db| retention::state(&db).is_ok_and(|state| !state.complete))
        {
            return;
        }
        if let Ok(mut run) = Run::begin(library, retention::JOB) {
            let result = retention::run(library, || idle.load(Ordering::Acquire));
            run.finish(result.is_ok(), result.ok());
        }
    }

    fn pc_job_setup(&self, settings: &Path, local: &Path) {
        let library = self.pc_library();
        if library.machine_settings_path().is_none() && settings.is_absolute() {
            library.use_machine_settings(settings.to_path_buf());
        }
        if local.is_absolute() {
            let _ = LAUNCHBOX_CACHE.set(local.join("launchbox"));
        }
    }
    pub fn pc_jobs(&self, settings: &Path, local: &Path) -> serde_json::Value {
        self.pc_job_setup(settings, local);
        serde_json::json!(snapshot(Some(self.pc_library())))
    }
    pub fn pc_stop_job(&self, id: &str) -> Result<(), String> {
        if !matches!(id, "characters" | "mangaSpines" | "videos" | "cardCutouts") {
            return Err("중지 미지원".into());
        }
        let library = self.pc_library();
        {
            let mut rows = runtime().lock().unwrap_or_else(|p| p.into_inner());
            let row = rows
                .get_mut(&(library.root().into(), id.to_owned()))
                .filter(|r| r.running)
                .ok_or("실행 중인 작업 없음")?;
            row.stop = true;
            row.manual = false;
        }
        match id {
            "videos" => library.stop_video_preparation(),
            "characters" => {
                library.wake_auto_characters();
            }
            "cardCutouts" => crate::card_cutouts::wake(),
            _ => {}
        }
        Ok(())
    }
    pub fn pc_auto_job(
        &self,
        id: &str,
        settings: &Path,
        local: &Path,
        server: bool,
        active: &AtomicBool,
    ) -> Result<String, String> {
        self.pc_job_setup(settings, local);
        let library = self.pc_library();
        if !active.load(Ordering::Acquire) {
            return Err("실행 취소".into());
        }
        let status = snapshot(Some(library))
            .into_iter()
            .find(|s| s.id == id)
            .ok_or("지원하지 않는 작업")?;
        if status.state == "unconfigured" {
            return Err("작업 설정 확인 필요".into());
        }
        if status.state == "running" {
            return Err("이미 실행 중".into());
        }
        if id == "cardCutouts" {
            if !server || !crate::card_cutouts::native_available(library) {
                return Err("서버와 카드 작업자 확인 필요".into());
            }
            library
                .ensure_cloud_send()
                .map_err(|_| "서버 보내기 보류 중")?;
            if !MemoEditor::pc_worker_runtime()
                .is_some_and(|config| config.sibling_script("card_cutout.py").is_file())
            {
                return Err("카드 누끼 실행 환경 설정 필요".into());
            }
        }
        if id == "cloudBackfill" {
            if !server || !library.cloud_sync_config().is_ok_and(|v| v.enabled) {
                return Err("서버 동기화 설정 확인 필요".into());
            }
            library
                .ensure_cloud_send()
                .map_err(|_| "서버 보내기 보류 중")?;
            if !matches!(
                library.cloud_backfill_control_state(),
                Ok(crate::BackfillControlState::Idle)
            ) {
                return Err("전체 업로드 상태 확인 필요".into());
            }
        }
        if id == retention::JOB {
            if status.pending == Some(0) {
                return Ok("정리할 기록 없음".into());
            }
            if !crate::workload::launch_maintenance_ready()
                || !crate::workload::startup_background_ready()
                || crate::workload::is_restricted()
            {
                return Err("앱 준비 중이거나 절약 모드 적용 중".into());
            }
        }
        if id == "catalog" {
            return self
                .pc_refresh_catalogs(true)
                .map(|v| v.unwrap_or_else(|| "갱신할 항목 없음".into()))
                .map_err(str::to_owned);
        }
        if id == "autoTags" {
            return native_auto_tags(library)
                .map(|n| format!("자동 태그 {n}개 처리"))
                .map_err(|_| "태그 가져오기 실패 · 경로·작업 상태 확인 필요".into());
        }
        let mut run = Run::reserve(library, id, true).map_err(|_| "다른 작업 진행 중")?;
        if let Some(total) = status.pending.filter(|_| id != retention::VACUUM_JOB) {
            progress(library, id, 0, total, Some(total), status.failed);
        }
        let _manual = ManualScope::enter(library, id);
        let result: Result<u64, String> = (|| match id {
            "characters" => {
                let config = MemoEditor::pc_worker_runtime().ok_or("캐릭터 인식 환경 설정 필요")?;
                self.suspend_organizer(false);
                library.start_character_incremental(config);
                if !library.wake_auto_characters() {
                    return Err("캐릭터 분석 시작 실패".into());
                }
                run.owned = false;
                Ok(0)
            }
            "launchbox" => {
                let path = LAUNCHBOX_CACHE
                    .get()
                    .ok_or("게임 정보 캐시 경로 확인 필요")?;
                crate::library::launchbox::refresh_now(path, &AtomicBool::new(false)).map_err(
                    |_| "게임 정보 갱신 실패 · 재시도 간격과 네트워크 확인 필요".to_owned(),
                )
            }
            "mangaSpines" => {
                let done = std::cell::Cell::new(0);
                let failed = std::cell::Cell::new(0);
                library
                    .pc_scan_books(
                        None,
                        || active.load(Ordering::Acquire),
                        |n, total, found, errors| {
                            done.set(found as u64);
                            failed.set(errors as u64);
                            progress(
                                library,
                                id,
                                n as u64,
                                total as u64,
                                Some(total.saturating_sub(n) as u64),
                                Some(errors as u64),
                            );
                        },
                    )
                    .map_err(str::to_owned)?;
                if failed.get() > 0 {
                    return Err(format!(
                        "책등 {}개 수집 · {}개 실패",
                        done.get(),
                        failed.get()
                    ));
                }
                Ok(done.get())
            }
            "cardCutouts" => {
                run.owned = false;
                crate::card_cutouts::wake();
                Ok(0)
            }
            retention::VACUUM_JOB => retention::vacuum(library),
            retention::JOB => {
                let key = library.library_id().map_err(|_| "라이브러리 확인 실패")?;
                let current = || {
                    active.load(Ordering::Acquire)
                        && library.library_id().is_ok_and(|latest| latest == key)
                };
                let count = retention::run(library, current).map_err(|_| "분석 기록 정리 실패")?;
                if !current() {
                    return Err("라이브러리 변경 또는 정리 중단".into());
                }
                Ok(count)
            }
            _ => dispatch_library(library, id).map_err(|err| match err {
                LibraryError::AutoJobBusy => "다른 작업 진행 중".into(),
                LibraryError::CloudSyncHeld => "서버 보내기 보류 중".into(),
                _ => "작업 실패 · 연결과 설정 확인 필요".into(),
            }),
        })();
        if !run.owned {
            return Ok("실행 요청 완료".into());
        }
        let stopped = stopped(library, id) || !active.load(Ordering::Acquire);
        match result {
            _ if stopped => {
                run.finish_with_error(false, None, Some("중지됨".into()));
                Ok("중지됨".into())
            }
            Ok(count) => {
                run.finish(true, Some(count));
                Ok(match id {
                    "backup" => format!("백업 완료 · {:.1} MiB", count as f64 / 1048576.0),
                    retention::VACUUM_JOB => {
                        format!("최적화 완료 · {:.1} MiB", count as f64 / 1048576.0)
                    }
                    _ => format!("완료 · {count}개 처리"),
                })
            }
            Err(message) => {
                run.finish_with_error(false, None, Some(message.clone()));
                Err(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn left(remaining: u64) -> CollectionUpdateStatus {
        CollectionUpdateStatus {
            remaining,
            ..Default::default()
        }
    }

    #[test]
    fn release_batches_end_when_done_cooling_down_or_stuck() {
        let count = |start, results: Vec<CollectionUpdateStatus>| {
            let mut results = results.into_iter();
            let mut calls = 0;
            batches(start, Default::default(), || {
                calls += 1;
                results.next()
            });
            calls
        };
        assert_eq!(count(0, vec![left(0)]), 0);
        assert_eq!(count(20, vec![left(12), left(4), left(0), left(0)]), 3);
        assert_eq!(count(20, vec![left(20), left(12)]), 1);
        let cooling = CollectionUpdateStatus {
            retry_at: Some("2026-12-25T00:00:00Z".into()),
            ..left(12)
        };
        assert_eq!(count(20, vec![cooling, left(4)]), 1);
    }
}
