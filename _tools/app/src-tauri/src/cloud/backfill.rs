//! CLOUD-006 배치 3: 전체 라이브러리 백필 큐 시딩 + 데스크톱 복제 워커.
//!
//! - 시딩: 모든 정상 자산을 `cloud_sync_queue`에 pending으로 등록한다.
//!   이미 synced인 자산은 건너뛴다. 재실행해도 중복 행이 생기지 않는다.
//!   최근 수집 자산이 먼저 처리되도록 updated_at에 collected_at을 쓴다.
//! - 워커: 한 번에 `BACKFILL_CONCURRENCY`개의 자산을 prepare → 업로드 →
//!   commit한다. 진행 단계는 큐 status(preparing/uploading/committing)로
//!   영속 기록되어 앱 재시작·네트워크 중단 후 이어진다. 재시도 가능 오류는
//!   pending으로, 영구 오류는 failed로 되돌린다.

use std::time::Duration;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::client::CloudClient;
use super::failure::CloudFailureReason;
use super::models::PreparedAssetUpload;
use super::sync::is_retryable_cloud_error;
use super::thumbnail_upload::{self, Journal, Thumbnail};
use crate::library::error::LibraryError;
use crate::library::Library;

/// 백필 워커의 동시 업로드 수. 설정 가능하도록 한 곳에 정의한다.
pub(crate) const BACKFILL_CONCURRENCY: usize = 4;
fn workload_concurrency(restricted: bool) -> usize {
    if restricted {
        1
    } else {
        BACKFILL_CONCURRENCY
    }
}
#[cfg(test)]
#[test]
fn workload_upload_concurrency_is_one_until_recovery_ends() {
    assert_eq!(workload_concurrency(true), 1);
    assert_eq!(workload_concurrency(false), 4);
}
/// Captured per pass; tests inject this value instead of changing the process profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BackfillWorkload {
    pub restricted: bool,
    pub prepare_videos: bool,
}
impl BackfillWorkload {
    fn current() -> Self {
        let restricted = crate::workload::is_restricted();
        Self {
            restricted,
            prepare_videos: restricted || crate::workload::is_hidden(),
        }
    }
    #[cfg(test)]
    const NORMAL: Self = Self {
        restricted: false,
        prepare_videos: false,
    };
}
/// 개별 자산 재시도 전 대기. 백필은 야간 최대 처리량이 목표라 짧게 유지한다.
const SUPERSEDED_UPLOAD_SQL: &str = "UPDATE cloud_sync_queue SET status='synced', synced_at=?1, last_error=NULL WHERE entity_type='asset' AND operation='upsert' AND status IN ('pending','failed') AND EXISTS (SELECT 1 FROM cloud_sync_queue newer WHERE newer.entity_type='asset' AND newer.entity_id=cloud_sync_queue.entity_id AND newer.operation='upsert' AND newer.revision>cloud_sync_queue.revision AND newer.status='synced')";
const RETRY_BACKOFF: Duration = Duration::from_secs(2);
const REPLICATION_ITEM_FAILURE_MESSAGE: &str =
    "전송하지 못한 자료가 있습니다. 연결과 원본 파일을 확인해 주세요.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BackfillControlState {
    Idle,
    Running,
    Paused,
}

impl BackfillControlState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Running => "running",
            Self::Paused => "paused",
        }
    }

    fn from_database(value: &str) -> Result<Self, LibraryError> {
        match value {
            "idle" => Ok(Self::Idle),
            "running" => Ok(Self::Running),
            "paused" => Ok(Self::Paused),
            _ => Err(LibraryError::InvalidCloudSyncQueueItem),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillSeedReport {
    pub seeded: u64,
    pub skipped_replicated: u64,
    pub skipped_problem: u64,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillBoundedSeedReport {
    pub selected: u64,
    pub newly_queued: u64,
    pub already_queued: u64,
    pub already_replicated: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillProgress {
    pub control_state: BackfillControlState,
    pub total_assets: u64,
    pub queued: u64,
    pub preparing: u64,
    pub uploading: u64,
    pub committing: u64,
    pub completed: u64,
    pub failed: u64,
    pub active_workers: u64,
    pub last_error: Option<String>,
    pub activity: Vec<super::activity::CloudActivity>,
    pub replication_enabled: bool,
    pub sync_held: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillRetryReport {
    pub retried: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillReconcileReport {
    pub requeued: u64,
    pub seeded_missing: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackfillRunSummary {
    pub committed: u64,
    pub retry_scheduled: u64,
    pub permanent_failures: u64,
}

impl Library {
    pub fn cloud_backfill_control_state(&self) -> Result<BackfillControlState, LibraryError> {
        let value = self.connection()?.query_row(
            "SELECT state FROM cloud_backfill_control WHERE singleton = 1",
            [],
            |row| row.get::<_, String>(0),
        )?;
        BackfillControlState::from_database(&value)
    }

    pub fn set_cloud_backfill_control_state(
        &self,
        state: BackfillControlState,
    ) -> Result<BackfillControlState, LibraryError> {
        self.connection()?.execute(
            "UPDATE cloud_backfill_control SET state = ?1, updated_at = ?2
             WHERE singleton = 1",
            params![state.as_str(), chrono::Utc::now().to_rfc3339()],
        )?;
        crate::activities::pause_group("cloud", (state == BackfillControlState::Paused).then(|| "일시 정지됨".into()));
        Ok(state)
    }

    pub fn reconcile_cloud_backfill(&self) -> Result<BackfillReconcileReport, LibraryError> {
        // An active worker must finish before its in-flight rows can be recovered.
        let _flight = self
            .replication_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let now = chrono::Utc::now().to_rfc3339();
        let interrupted = transaction.execute(
            "UPDATE cloud_sync_queue
             SET status = 'pending', updated_at = ?1,
                 last_error = COALESCE(last_error, 'interrupted before completion')
             WHERE entity_type = 'asset' AND operation = 'upsert'
               AND status IN ('preparing', 'uploading', 'committing')
               AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                    OR entity_id IN (SELECT asset_id FROM cloud_backfill_scope))",
            [&now],
        )? as u64;
        let thumbnail_waiting = transaction.execute(
            "UPDATE cloud_sync_queue
             SET status = 'pending', updated_at = ?1, last_error = NULL
             WHERE entity_type = 'asset' AND operation = 'upsert'
               AND status = 'failed' AND last_error = ?2
               AND EXISTS (
                 SELECT 1 FROM assets
                 WHERE assets.id = cloud_sync_queue.entity_id
                   AND assets.thumbnail_relative_path IS NOT NULL
               )
               AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                    OR entity_id IN (SELECT asset_id FROM cloud_backfill_scope))",
            params![now, LibraryError::CloudThumbnailUnavailable.to_string()],
        )? as u64;
        let missing_assets = {
            let mut statement = transaction.prepare(
                "SELECT asset.id, asset.collected_at
                 FROM assets AS asset
                 WHERE asset.status = 'normal'
                   AND NOT EXISTS (SELECT 1 FROM asset_authority_state canonical WHERE canonical.asset_id=asset.id AND canonical.server_created=1) -- is_server_owned, set-based
                   AND NOT EXISTS (
                     SELECT 1 FROM cloud_sync_queue AS queue
                     WHERE queue.entity_type = 'asset'
                       AND queue.entity_id = asset.id
                       AND queue.operation = 'upsert'
                   )
                   AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                        OR asset.id IN (SELECT asset_id FROM cloud_backfill_scope))
                 ORDER BY asset.collected_at DESC, asset.id"
            )?;
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        for (asset_id, collected_at) in &missing_assets {
            super::queue::enqueue_asset_upsert(&transaction, asset_id, collected_at)?;
        }
        transaction.commit()?;
        Ok(BackfillReconcileReport {
            requeued: interrupted + thumbnail_waiting,
            seeded_missing: missing_assets.len() as u64,
        })
    }

    pub(crate) fn requeue_cloud_asset_after_thumbnail_ready(
        &self,
        asset_id: &str,
    ) -> Result<bool, LibraryError> {
        let changed = self.connection()?.execute(
            "UPDATE cloud_sync_queue
             SET status = 'pending', updated_at = ?2, last_error = NULL
             WHERE entity_type = 'asset' AND entity_id = ?1 AND operation = 'upsert'
               AND status = 'failed' AND last_error = ?3",
            params![
                asset_id,
                chrono::Utc::now().to_rfc3339(),
                LibraryError::CloudThumbnailUnavailable.to_string()
            ],
        )?;
        Ok(changed > 0)
    }

    /// 전체 라이브러리 자산을 백필 큐에 등록한다. 이미 synced인 자산은
    /// 건너뛴다. 멱등: UNIQUE(entity_type, entity_id, operation, revision)
    /// 보호로 재실행해도 중복 행이 생기지 않는다. 최근 수집 자산이 먼저
    /// 처리되도록 updated_at에 collected_at을 쓴다.
    pub fn seed_cloud_backfill_queue(&self) -> Result<BackfillSeedReport, LibraryError> {
        let connection = self.connection()?;
        connection.execute("DELETE FROM cloud_backfill_scope", [])?;

        // 카운트는 삽입 실패 추정이 아니라 명시적 질의로 계산한다.
        // total_candidates: 정상 자산 전체 / already_replicated: 큐에 synced 행이
        // 있는 자산 / eligible: 백필이 필요한 자산(= candidates).
        let total_candidates = connection.query_row(
            "SELECT COUNT(*) FROM assets WHERE status = 'normal'",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;
        let already_replicated = connection.query_row(
            "SELECT COUNT(*) FROM assets AS asset
             WHERE asset.status = 'normal'
               AND EXISTS (
                   SELECT 1 FROM cloud_sync_queue AS queue
                   WHERE queue.entity_type = 'asset'
                     AND queue.entity_id = asset.id
                     AND queue.operation = 'upsert'
                     AND queue.status = 'synced'
               )",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;

        let candidates: Vec<(String, String)> = {
            let mut statement = connection.prepare(
                "SELECT asset.id, asset.collected_at
                 FROM assets AS asset
                 WHERE asset.status = 'normal'
                   AND NOT EXISTS (SELECT 1 FROM asset_authority_state canonical WHERE canonical.asset_id=asset.id AND canonical.server_created=1) -- is_server_owned, set-based
                   AND NOT EXISTS (
                       SELECT 1 FROM cloud_sync_queue AS queue
                       WHERE queue.entity_type = 'asset'
                         AND queue.entity_id = asset.id
                         AND queue.operation = 'upsert'
                         AND queue.status = 'synced'
                   )
                 ORDER BY asset.collected_at DESC, asset.id",
            )?;
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        eprintln!(
            "cloud backfill seeding: {} candidates, {already_replicated} already replicated",
            candidates.len()
        );

        let mut seeded = 0u64;
        for (asset_id, collected_at) in candidates {
            let inserted = connection.execute(
                "INSERT INTO cloud_sync_queue (
                     id, entity_type, entity_id, operation, status, revision, updated_at
                 ) VALUES (?1, 'asset', ?2, 'upsert', 'pending', 1, ?3)
                 ON CONFLICT(entity_type, entity_id, operation, revision) DO NOTHING",
                params![uuid::Uuid::new_v4().to_string(), asset_id, collected_at],
            )?;
            seeded += u64::from(inserted == 1);
        }

        eprintln!(
            "cloud backfill seeding done: total_candidates={total_candidates} seeded={seeded} already_replicated={already_replicated}"
        );
        Ok(BackfillSeedReport {
            seeded,
            skipped_replicated: already_replicated,
            skipped_problem: 0,
        })
    }

    #[cfg(test)]
    /// Staged production rollout 전용: 선택된 자산만 현재 worker scope로
    /// 고정하고 기존 큐에 멱등 등록한다. 정상 full seed는 이 scope를 지운다.
    pub fn seed_bounded_cloud_backfill(
        &self,
        asset_ids: &[String],
    ) -> Result<BackfillBoundedSeedReport, LibraryError> {
        if asset_ids.is_empty() || asset_ids.len() > 500 {
            return Err(LibraryError::InvalidCloudSyncQueueItem);
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM cloud_backfill_scope", [])?;

        let mut newly_queued = 0u64;
        let mut already_queued = 0u64;
        let mut already_replicated = 0u64;
        let mut unique_ids = std::collections::BTreeSet::new();
        for asset_id in asset_ids {
            if !unique_ids.insert(asset_id.clone()) {
                return Err(LibraryError::InvalidCloudSyncQueueItem);
            }
            let collected_at = transaction
                .query_row(
                    "SELECT collected_at FROM assets WHERE id = ?1 AND status = 'normal'",
                    [asset_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
                .ok_or(LibraryError::AssetNotFound)?;
            if crate::library::asset_authority::is_server_owned(&transaction, asset_id)? {
                already_replicated += 1;
                continue;
            }
            transaction.execute(
                "INSERT INTO cloud_backfill_scope (asset_id) VALUES (?1)",
                [asset_id],
            )?;
            let status = transaction
                .query_row(
                    "SELECT status FROM cloud_sync_queue
                     WHERE entity_type = 'asset' AND entity_id = ?1
                       AND operation = 'upsert' AND revision = 1",
                    [asset_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()?;
            match status.as_deref() {
                Some("synced") => already_replicated += 1,
                Some(_) => already_queued += 1,
                None => {
                    transaction.execute(
                        "INSERT INTO cloud_sync_queue (
                            id, entity_type, entity_id, operation, status, revision, updated_at
                         ) VALUES (?1, 'asset', ?2, 'upsert', 'pending', 1, ?3)",
                        params![uuid::Uuid::new_v4().to_string(), asset_id, collected_at],
                    )?;
                    newly_queued += 1;
                }
            }
        }
        transaction.commit()?;
        Ok(BackfillBoundedSeedReport {
            selected: unique_ids.len() as u64,
            newly_queued,
            already_queued,
            already_replicated,
        })
    }

    /// 백필 큐의 영속 상태 요약(queued/preparing/uploading/committing/
    /// completed/failed).
    pub fn cloud_backfill_progress(&self) -> Result<BackfillProgress, LibraryError> {
        let sync_held = self
            .cloud_sync_config()?
            .api_base_url
            .is_some_and(|endpoint| self.sync_held(&endpoint));
        let connection = self.connection()?;
        let (scope_count, control_value, replication_enabled): (i64, String, bool) = connection.query_row(
            "SELECT (SELECT COUNT(*) FROM cloud_backfill_scope), control.state, settings.cloud_sync_enabled
             FROM cloud_backfill_control AS control CROSS JOIN library_settings AS settings
             WHERE control.singleton = 1 AND settings.singleton = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        // Read each normal Asset once. The unique queue index on
        // (entity_type, entity_id, operation, revision) finds its latest revision;
        // authority presence only completes Assets with no upsert history.
        let mut counts = std::collections::HashMap::new();
        let mut normal_assets = 0;
        let mut server_present_without_upsert = 0;
        let mut unresolved_replication_item_error = false;
        let mut last_error = None;
        {
            let mut statement = connection.prepare(
                "SELECT queue.status, COUNT(*),
                        SUM(queue.id IS NULL AND authority.lifecycle = 'normal'),
                        MAX(queue.status != 'synced' AND queue.last_error IS NOT NULL),
                        MAX(queue.status = 'failed' AND queue.last_error IS NOT NULL)
                 FROM assets AS asset
                 LEFT JOIN cloud_sync_queue AS queue ON queue.id = (
                     SELECT latest.id FROM cloud_sync_queue AS latest
                     WHERE latest.entity_type = 'asset' AND latest.entity_id = asset.id
                       AND latest.operation = 'upsert'
                     ORDER BY latest.revision DESC LIMIT 1
                 )
                 LEFT JOIN asset_authority_state AS authority ON authority.asset_id = asset.id
                 WHERE asset.status = 'normal'
                   AND (?1 = 0 OR asset.id IN (SELECT asset_id FROM cloud_backfill_scope))
                 GROUP BY queue.status",
            )?;
            let mut rows = statement.query([scope_count])?;
            while let Some(row) = rows.next()? {
                let status: Option<String> = row.get(0)?;
                let count = row.get::<_, i64>(1)? as u64;
                normal_assets += count;
                server_present_without_upsert += row.get::<_, Option<i64>>(2)?.unwrap_or(0) as u64;
                unresolved_replication_item_error |=
                    row.get::<_, Option<bool>>(3)?.unwrap_or(false);
                if row.get::<_, Option<bool>>(4)?.unwrap_or(false) {
                    last_error = Some(REPLICATION_ITEM_FAILURE_MESSAGE.to_owned());
                }
                if let Some(status) = status {
                    counts.insert(status, count);
                }
            }
        }
        let count = |status: &str| counts.get(status).copied().unwrap_or(0);
        // A bounded scope includes selected missing/trashed Assets in its total,
        // even though they contribute no upload state.
        let total_assets = if scope_count > 0 {
            scope_count as u64
        } else {
            normal_assets
        };
        let preparing = count("preparing");
        let uploading = count("uploading");
        let committing = count("committing");
        let queued = count("pending");
        let failed = count("failed");
        let replication_work_remains = queued + preparing + uploading + committing + failed > 0;
        let mut activity = super::activity::read_activity(&connection)?;
        if let Some(replication) = activity
            .iter_mut()
            .find(|item| item.direction == "replication")
        {
            let resolved_item_error = !unresolved_replication_item_error
                && replication.last_error.as_deref() == Some(REPLICATION_ITEM_FAILURE_MESSAGE);
            // A pass-level failure (it carries a reason code) is only recorded when a pass
            // runs, and a pass runs only when there is work. Once no work remains, no later
            // pass can clear it, so it would stay visible indefinitely.
            let stale_pass_error = !replication_work_remains && replication.last_reason.is_some();
            if resolved_item_error || stale_pass_error {
                replication.last_error = None;
                replication.last_reason = None;
                replication.problems = 0;
            }
        }
        let progress = BackfillProgress {
            control_state: BackfillControlState::from_database(&control_value)?,
            total_assets,
            queued,
            preparing,
            uploading,
            committing,
            completed: count("synced") + server_present_without_upsert,
            failed,
            active_workers: preparing + uploading + committing,
            last_error,
            activity,
            sync_held,
            replication_enabled,
        };
        let remaining =
            progress.queued + progress.preparing + progress.uploading + progress.committing;
        if remaining > 0 {
            let reason = if !progress.replication_enabled {
                Some("동기화 꺼짐")
            } else if progress.control_state == BackfillControlState::Paused {
                Some("일시 정지됨")
            } else if progress.sync_held {
                Some("보내기 보류")
            } else {
                None
            };
            crate::activities::report(
                "cloud-upload",
                "cloud_upload",
                "클라우드 업로드",
                if reason.is_some() {
                    "paused"
                } else {
                    "running"
                },
                progress.completed,
                Some(progress.total_assets),
                Some(format!("{remaining}개 남음")),
                Some("cloud"),
                reason.map(str::to_owned),
                None,
            );
        } else {
            crate::activities::finish("cloud-upload", None);
        }
        if progress.failed > 0 {
            crate::activities::report(
                "cloud-upload-problem",
                "cloud_upload_problem",
                "클라우드 업로드 문제",
                "failed",
                progress.failed,
                None,
                None,
                None,
                None,
                Some(
                    progress
                        .last_error
                        .clone()
                        .unwrap_or_else(|| format!("업로드 실패 {}개", progress.failed)),
                ),
            );
        } else {
            crate::activities::clear_dismissed("cloud-upload-problem");
        }
        Ok(progress)
    }

    /// failed 상태의 백필 항목을 pending으로 되돌려 재시도 가능하게 한다.
    /// 영구 오류(원본 소실 등)도 명시적 사용자 재시도 시에는 다시 검사한다
    /// (원본이 복구되었을 수 있음). 재시도는 개별 자산 단위로 독립적이다.
    pub fn retry_failed_cloud_backfill(&self) -> Result<BackfillRetryReport, LibraryError> {
        let connection = self.connection()?;
        let now = chrono::Utc::now().to_rfc3339();
        let changed = connection.execute(
            "UPDATE cloud_sync_queue
             SET status = 'pending', updated_at = ?1
             WHERE entity_type = 'asset' AND operation = 'upsert'
               AND status = 'failed'
               AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                    OR entity_id IN (SELECT asset_id FROM cloud_backfill_scope))",
            [now],
        )? as u64;
        eprintln!("cloud backfill retry: {changed} failed items requeued");
        Ok(BackfillRetryReport { retried: changed })
    }

    /// 백필 워커 한 사이클: 동시에 최대 `BACKFILL_CONCURRENCY`개의 자산을
    /// 처리한다. 한 자산의 실패는 독립적으로 기록되고 나머지 처리를 막지
    /// 않는다. 재시도 가능 오류는 해당 워커가 잠시 대기 후 다음 자산을
    /// 계속 가져간다.
    pub fn run_cloud_backfill_cycle(&self) -> Result<BackfillRunSummary, LibraryError> {
        crate::auto_jobs::tracked(self, "cloudBackfill", || self.run_cloud_backfill_cycle_inner(), |r| (r.permanent_failures + r.retry_scheduled == 0, Some(r.committed)))
    }
    fn run_cloud_backfill_cycle_inner(&self) -> Result<BackfillRunSummary, LibraryError> {
        self.ensure_cloud_send()?;
        let config = self.cloud_sync_config()?;
        if !config.enabled && !crate::auto_jobs::manual(self, "cloudBackfill") {
            return Ok(BackfillRunSummary::default());
        }
        let new_ingests = self.new_ingest_json();
        let eligible = {
            let connection = self.connection()?;
            Self::cloud_backfill_tick_on(
                &connection,
                &new_ingests,
                crate::workload::is_restricted() && !crate::auto_jobs::manual(self, "cloudBackfill"),
                crate::auto_jobs::manual(self,"cloudBackfill"),
            )?
        };
        if !eligible {
            return Ok(BackfillRunSummary::default());
        }
        self.begin_cloud_activity("replication")?;
        let result = self.run_configured_cloud_backfill_cycle(config);
        let (processed, problems, error, reason) = match &result {
            Err(LibraryError::CloudSyncHeld) => (0, 0, None, None),
            Ok(summary) => (summary.committed, summary.retry_scheduled + summary.permanent_failures,
                (summary.retry_scheduled + summary.permanent_failures > 0).then_some(REPLICATION_ITEM_FAILURE_MESSAGE), None),
            Err(LibraryError::CloudReplicationUpgradeRequired) => (0, 1, Some("서버 업데이트가 필요하여 동기화를 일시정지했습니다. 서버 업데이트 후 실패 항목 재시도와 계속을 선택해 주세요."), None),
            Err(error) => (0, 1, Some("복제 연결을 확인하지 못했습니다. 서버 주소·연결 키와 네트워크를 확인해 주세요."),
                Some(CloudFailureReason::from_error(error))),
        };
        self.finish_cloud_activity_with("replication", processed, problems, error, reason)?;
        result
    }

    fn cloud_backfill_tick_on(
        connection: &rusqlite::Connection,
        new_ingests: &str,
        restricted: bool,
        manual: bool,
    ) -> Result<bool, LibraryError> {
        // A fully drained queue needs no UPDATE statement (nor its write lock).
        let outstanding: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM cloud_sync_queue WHERE entity_type='asset' AND operation='upsert' AND status IN ('pending','failed'))
                 OR EXISTS(SELECT 1 FROM cloud_backfill_control WHERE singleton=1 AND state='running')",
            [], |r| r.get(0),
        )?;
        if !outstanding {
            return Ok(false);
        }
        let superseded: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM cloud_sync_queue WHERE entity_type='asset' AND operation='upsert'
                AND status IN ('pending','failed') AND EXISTS(SELECT 1 FROM cloud_sync_queue newer
                    WHERE newer.entity_type='asset' AND newer.entity_id=cloud_sync_queue.entity_id
                      AND newer.operation='upsert' AND newer.revision>cloud_sync_queue.revision AND newer.status='synced'))",
            [], |r| r.get(0),
        )?;
        if superseded {
            connection.execute(SUPERSEDED_UPLOAD_SQL, [chrono::Utc::now().to_rfc3339()])?;
        }
        let eligible = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM cloud_sync_queue q JOIN assets a ON a.id=q.entity_id
             WHERE a.status='normal' AND q.entity_type='asset' AND q.operation='upsert' AND q.status='pending'
             AND NOT EXISTS(SELECT 1 FROM cloud_sync_queue busy WHERE busy.entity_type='asset' AND busy.entity_id=q.entity_id AND busy.status IN ('processing','preparing','uploading','committing'))
             AND NOT EXISTS(SELECT 1 FROM cloud_sync_queue newer WHERE newer.entity_type='asset' AND newer.entity_id=q.entity_id AND newer.operation='upsert' AND newer.revision>q.revision)
             AND (?3 OR NOT EXISTS(SELECT 1 FROM cloud_backfill_control WHERE singleton=1 AND state='paused'))
             AND ((?1 AND q.entity_id IN (SELECT value FROM json_each(?2))) OR
                  (NOT ?1 AND (NOT EXISTS(SELECT 1 FROM cloud_backfill_scope) OR q.entity_id IN (SELECT asset_id FROM cloud_backfill_scope)))))",
            params![restricted, new_ingests, manual], |r| r.get::<_, bool>(0))?;
        if !eligible {
            let running: bool = connection.query_row(
                "SELECT state='running' FROM cloud_backfill_control WHERE singleton=1",
                [],
                |r| r.get(0),
            )?;
            if !restricted && running {
                connection.execute("UPDATE cloud_backfill_control SET state='idle',updated_at=?1 WHERE singleton=1 AND state='running'
                    AND NOT EXISTS(SELECT 1 FROM cloud_sync_queue WHERE entity_type='asset' AND operation='upsert'
                    AND status IN ('pending','preparing','uploading','committing')
                    AND (NOT EXISTS(SELECT 1 FROM cloud_backfill_scope) OR entity_id IN (SELECT asset_id FROM cloud_backfill_scope)))", [chrono::Utc::now().to_rfc3339()])?;
            }
            return Ok(false);
        }
        Ok(true)
    }

    fn run_configured_cloud_backfill_cycle(
        &self,
        config: super::models::CloudSyncConfig,
    ) -> Result<BackfillRunSummary, LibraryError> {
        let base_url = config
            .api_base_url
            .ok_or(LibraryError::InvalidCloudSyncConfig)?;
        // Original upload tickets require the publisher principal.
        let token = crate::library::credential::read_cloud_publisher_token_os()?;
        let token = token.expose();
        let client = self.cloud_client(&base_url)?;
        let manual = crate::auto_jobs::manual(self, "cloudBackfill");
        self.run_cloud_backfill_cycle_with_workload(&client, &token, || {
            if manual { BackfillWorkload { restricted: false, prepare_videos: false } } else { BackfillWorkload::current() }
        })
    }

    #[cfg(test)]
    pub(crate) fn run_cloud_backfill_cycle_with_client(
        &self,
        client: &CloudClient,
        token: &str,
    ) -> Result<BackfillRunSummary, LibraryError> {
        self.run_cloud_backfill_cycle_with_workload(client, token, || BackfillWorkload::NORMAL)
    }

    pub(crate) fn run_cloud_backfill_cycle_with_workload(
        &self,
        client: &CloudClient,
        token: &str,
        workload: impl Fn() -> BackfillWorkload + Sync,
    ) -> Result<BackfillRunSummary, LibraryError> {
        self.ensure_send_to(client.base())?;
        client.ensure_send()?;
        let Ok(_flight) = self.replication_lock.try_lock() else {
            return Ok(BackfillRunSummary::default());
        };
        let policy = workload();
        let restricted = policy.restricted;
        let summary = std::sync::Arc::new(std::sync::Mutex::new(BackfillRunSummary::default()));
        let upgrade_required = std::sync::atomic::AtomicBool::new(false);
        let library = std::sync::Arc::new(self.clone());
        let token = std::sync::Arc::new(token.to_owned());

        std::thread::scope(|scope| {
            for _ in 0..workload_concurrency(restricted) {
                let library = std::sync::Arc::clone(&library);
                let client = client;
                let token = std::sync::Arc::clone(&token);
                let summary = std::sync::Arc::clone(&summary);
                let upgrade_required = &upgrade_required;
                let workload = &workload;
                scope.spawn(move || {
                    // 재시도 가능 오류도 사이클당 최대 N회로 제한한다. 무한
                    // 재시도는 야간 백필이 끝나지 않는 원인이 된다. 남은
                    // 재시도는 다음 사이클(수동/예약)에서 이어간다.
                    let mut consecutive_retries = 0u32;
                    const MAX_CONSECUTIVE_RETRIES: u32 = 3;
                    loop {
                        if workload() != policy { break; }
                        match library.replicate_next_cloud_asset_with_workload(client, &token, policy, workload, |id| library.prepare_upload_video(id)) {
                            Ok(Some(_)) => {
                                summary.lock().unwrap().committed += 1;
                                consecutive_retries = 0;
                                if restricted { break; }
                            }
                            Ok(None) => break,
                            Err(CloudBackfillError::Retryable(asset_id, message)) => {
                                summary.lock().unwrap().retry_scheduled += 1;
                                consecutive_retries += 1;
                                eprintln!("cloud backfill retryable {asset_id}: {message}");
                                if consecutive_retries >= MAX_CONSECUTIVE_RETRIES {
                                    eprintln!(
                                        "cloud backfill giving up for this cycle after {consecutive_retries} consecutive retries"
                                    );
                                    break;
                                }
                                if restricted { break; }
                                std::thread::sleep(RETRY_BACKOFF);
                            }
                            Err(CloudBackfillError::Permanent(asset_id, message)) => {
                                summary.lock().unwrap().permanent_failures += 1;
                                eprintln!("cloud backfill permanent failure {asset_id}: {message}");
                                consecutive_retries = 0;
                                if restricted { break; }
                            }
                            Err(CloudBackfillError::Library(error)) => {
                                if matches!(error, LibraryError::CloudReplicationUpgradeRequired) {
                                    upgrade_required.store(true, std::sync::atomic::Ordering::Release);
                                }
                                eprintln!("cloud backfill library error: {error}");
                                break;
                            }
                        }
                    }
                });
            }
        });

        if upgrade_required.load(std::sync::atomic::Ordering::Acquire) {
            return Err(LibraryError::CloudReplicationUpgradeRequired);
        }
        let summary = std::sync::Arc::try_unwrap(summary)
            .map_err(|_| LibraryError::InvalidCloudSyncQueueItem)?
            .into_inner()
            .unwrap_or_default();
        eprintln!(
            "cloud backfill cycle summary: committed={} retry_scheduled={} permanent_failures={}",
            summary.committed, summary.retry_scheduled, summary.permanent_failures
        );
        Ok(summary)
    }

    /// 테스트 전용: 백필 클레임 순서(최신 우선)를 검증한다.
    #[cfg(test)]
    pub(crate) fn claim_next_backfill_for_test(
        &self,
    ) -> Result<Option<PreparedAssetUpload>, LibraryError> {
        Ok(self.claim_backfill_with_policy(false))
    }

    /// 테스트 전용: 단일 자산 복제를 직접 구동한다(사이클 동시성 없이).
    #[cfg(test)]
    pub(crate) fn replicate_next_cloud_asset_with_client(
        &self,
        client: &CloudClient,
        token: &str,
    ) -> Result<Option<String>, CloudBackfillError> {
        self.replicate_next_cloud_asset(client, token)
    }

    /// 큐에서 다음 자산을 꺼내 prepare → 업로드 → commit까지 완주한다.
    /// 자산 하나의 실패는 호출자에게 CloudBackfillError로 보고되고 큐 상태에
    /// 영속 반영된다. Ok(None)이면 큐가 비어 있다.
    #[cfg(test)]
    pub(crate) fn replicate_next_cloud_asset(
        &self,
        client: &CloudClient,
        token: &str,
    ) -> Result<Option<String>, CloudBackfillError> {
        self.replicate_next_cloud_asset_with_workload(
            client,
            token,
            BackfillWorkload::NORMAL,
            || BackfillWorkload::NORMAL,
            |id| self.prepare_upload_video(id),
        )
    }

    pub(crate) fn replicate_next_cloud_asset_with_workload(
        &self,
        client: &CloudClient,
        token: &str,
        policy: BackfillWorkload,
        current_workload: impl Fn() -> BackfillWorkload,
        prepare_video: impl Fn(&str) -> Result<(), LibraryError>,
    ) -> Result<Option<String>, CloudBackfillError> {
        self.ensure_send_to(client.base()).map_err(CloudBackfillError::Library)?;
        client.ensure_send().map_err(CloudBackfillError::Library)?;
        let Some(prepared) = self.claim_backfill_with_policy(policy.restricted) else {
            return Ok(None);
        };
        let asset_id = prepared.queue.entity_id.clone();
        let queue_id = prepared.queue.id.clone();
        eprintln!(
            "cloud backfill upload start: asset={asset_id} kind={} size={}",
            prepared.kind, prepared.size_bytes
        );

        self.set_backfill_status(&queue_id, "uploading")
            .map_err(CloudBackfillError::Library)?;
        let journal = client
            .thumbnail_journal(self.root(), &format!("replication:{queue_id}"))
            .map_err(CloudBackfillError::Library)?;
        // Recover the exact commit before consulting fresh metadata or re-uploading.
        // The server may already have committed even though its response was lost.
        if let Some(commit) = journal
            .load()
            .map_err(CloudBackfillError::Library)?
            .and_then(|operation| operation.commit)
        {
            if let Err(error) =
                thumbnail_upload::commit_replication(client, &journal, &commit, token)
            {
                self.backfill_failure(&queue_id, &error)
                    .map_err(CloudBackfillError::Library)?;
                return Err(classify_backfill_error(asset_id, &error));
            }
            self.mark_cloud_sync_synced(&queue_id)
                .map_err(CloudBackfillError::Library)?;
            self.remember_new_ingest(&asset_id, false);
            return Ok(Some(asset_id));
        }
        // 0. 로컬 원본 검증을 네트워크 작업보다 먼저 한다. 원본이 없는 자산은
        // 서버와 아무 통신 없이 영구 실패로 처리된다(개별 자산 격리).
        let source = match self.open_validated_cloud_source(&prepared) {
            Ok(source) => source,
            Err(error) => {
                self.backfill_failure(&queue_id, &error)
                    .map_err(CloudBackfillError::Library)?;
                return Err(classify_backfill_error(asset_id, &error));
            }
        };

        // 1. 서버 prepare (멱등). 이미 커밋된 자산이면 업로드를 건너뛴다.
        let prepare_result = match client.replication_prepare(prepared_metadata(&prepared), token) {
            Ok(result) => result,
            Err(error) => {
                self.backfill_failure(&queue_id, &error)
                    .map_err(CloudBackfillError::Library)?;
                return Err(classify_backfill_error(asset_id, &error));
            }
        };
        let Some(expected_revision) = prepare_result.metadata_revision else {
            let error = LibraryError::CloudReplicationUpgradeRequired;
            self.pause_backfill_for_upgrade(&queue_id)
                .map_err(CloudBackfillError::Library)?;
            return Err(CloudBackfillError::Library(error));
        };
        if prepare_result.already_committed {
            // 원본/썸네일은 그대로다. 관계-only 변경(revision 상승)이라도
            // 커밋을 다시 보내 classification_ids를 수렴시킨다. 서버 commit은
            // 멱등 업서트라 안전하다.
            let commit_payload = self
                .backfill_commit_payload(&prepared)
                .map_err(|error| classify_backfill_error(asset_id.clone(), &error))?;
            let result = (|| {
                let mut request = commit_payload_wire(&commit_payload, expected_revision);
                if prepare_result.thumbnail_write_epoch.is_some()
                    || client.thumbnail_route_exists(token)?
                {
                    request.thumbnail = None;
                    request.thumbnail_mode = Some("retain".into());
                }
                thumbnail_upload::commit_replication(client, &journal, &request, token)
            })();
            if let Err(error) = result {
                self.backfill_failure(&queue_id, &error)
                    .map_err(CloudBackfillError::Library)?;
                return Err(classify_backfill_error(asset_id, &error));
            }
            self.mark_cloud_sync_synced(&queue_id)
                .map_err(CloudBackfillError::Library)?;
            self.remember_new_ingest(&asset_id, false);
            eprintln!("cloud backfill re-committed relations only: asset={asset_id}");
            return Ok(Some(asset_id));
        }

        // 2. 원본 + 썸네일 업로드(기존 presign 흐름 재사용).
        let upload_result = client
            .upload_asset(&prepared, source, token)
            .and_then(|()| {
                // Preserve normal prepare/original/thumbnail ordering. Native preparation
                // is only needed when the UI preparer is paused or the window is hidden.
                // The window/profile may change while the original is uploading.
                // Re-evaluate ownership here so a newly paused UI cannot strand this item.
                if current_workload().prepare_videos && prepared.kind == "video" {
                    prepare_video(&asset_id).map_err(|error| {
                        eprintln!("upload video preparation failed: {error}");
                        LibraryError::CloudThumbnailUnavailable
                    })?;
                }
                self.upload_backfill_thumbnail(client, &journal, &prepared, token)
            });
        let thumbnail = match upload_result {
            Ok(thumbnail) => thumbnail,
            Err(error) => {
                self.backfill_failure(&queue_id, &error)
                    .map_err(CloudBackfillError::Library)?;
                return Err(classify_backfill_error(asset_id, &error));
            }
        };

        // 3. 커밋: 메타데이터 + 분류 관계를 원자적으로 기록한다.
        self.set_backfill_status(&queue_id, "committing")
            .map_err(CloudBackfillError::Library)?;
        let commit_payload = self
            .backfill_commit_payload(&prepared)
            .map_err(|error| classify_backfill_error(asset_id.clone(), &error))?;
        let mut request = commit_payload_wire(&commit_payload, expected_revision);
        match thumbnail {
            Thumbnail::Upload(upload_id) => {
                request.thumbnail = None;
                request.thumbnail_mode = Some("upload".into());
                request.thumbnail_upload_id = Some(upload_id);
            }
            Thumbnail::Legacy(variant) => request.thumbnail = Some(variant),
        }
        if let Err(error) = thumbnail_upload::commit_replication(client, &journal, &request, token)
        {
            self.backfill_failure(&queue_id, &error)
                .map_err(CloudBackfillError::Library)?;
            return Err(classify_backfill_error(asset_id, &error));
        }

        self.mark_cloud_sync_synced(&queue_id)
            .map_err(CloudBackfillError::Library)?;
        self.remember_new_ingest(&asset_id, false);
        eprintln!("cloud backfill committed: asset={asset_id}");
        Ok(Some(asset_id))
    }

    fn pause_backfill_for_upgrade(&self, queue_id: &str) -> Result<(), LibraryError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let now = chrono::Utc::now().to_rfc3339();
        transaction.execute(
            "UPDATE cloud_sync_queue SET status='pending', updated_at=?2, last_error=?3 WHERE id=?1 AND status IN ('preparing','uploading')",
            params![queue_id, now, LibraryError::CloudReplicationUpgradeRequired.to_string()],
        )?;
        transaction.execute(
            "UPDATE cloud_backfill_control SET state='paused', updated_at=?1 WHERE singleton=1",
            [&now],
        )?;
        transaction.commit()?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn claim_light_backfill_for_test(&self) -> Option<PreparedAssetUpload> {
        self.claim_backfill_with_policy(true)
    }
    fn claim_backfill_with_policy(&self, restricted: bool) -> Option<PreparedAssetUpload> {
        // 백필 전용 클레임: 최근 수집 자산부터(updated_at DESC) 원자적으로
        // preparing으로 전이한다. 점증 동기화(sync.rs)는 FIFO(ASC)을 유지해
        // 서로 간섭하지 않는다. 비디오 reserve와 같은 UPDATE...RETURNING 패턴.
        let new_ingests = self.new_ingest_json();
        let mut connection = self.connection().ok()?;
        let transaction = connection.transaction().ok()?;
        transaction
            .execute(SUPERSEDED_UPLOAD_SQL, [chrono::Utc::now().to_rfc3339()])
            .ok()?;
        let claimed = transaction
            .query_row(
                "SELECT queue.id, queue.entity_id, asset.media_kind,
                        asset.relative_path, asset.byte_size, asset.content_hash
                 FROM cloud_sync_queue AS queue
                 JOIN assets AS asset ON asset.id = queue.entity_id
                 WHERE queue.status = 'pending'
                   AND (?3 OR EXISTS (SELECT 1 FROM library_settings WHERE singleton = 1 AND cloud_sync_enabled = 1))
                   AND queue.entity_type = 'asset'
                   AND queue.operation = 'upsert'
                   AND NOT EXISTS (SELECT 1 FROM cloud_sync_queue busy
                       WHERE busy.entity_type='asset' AND busy.entity_id=queue.entity_id
                       AND busy.status IN ('processing','preparing','uploading','committing'))
                   AND NOT EXISTS (SELECT 1 FROM cloud_sync_queue newer
                       WHERE newer.entity_type='asset' AND newer.entity_id=queue.entity_id
                       AND newer.operation='upsert' AND newer.revision > queue.revision)
                   AND asset.status = 'normal'
                   AND ((?1 = 1 AND queue.entity_id IN (SELECT value FROM json_each(?2)))
                        OR (?1 = 0 AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                        OR queue.entity_id IN (SELECT asset_id FROM cloud_backfill_scope))))
                   AND NOT EXISTS (
                       SELECT 1 FROM cloud_backfill_control
                       WHERE singleton = 1 AND state = 'paused' AND NOT ?3
                   )
                 ORDER BY queue.updated_at DESC, queue.id
                 LIMIT 1",
                params![restricted, new_ingests, crate::auto_jobs::manual_active(self, "cloudBackfill")],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()
            .ok()?;
        let Some((queue_id, asset_id, media_kind, relative_path, byte_size, sha256)) = claimed
        else {
            transaction.commit().ok()?;
            return None;
        };
        transaction
            .execute(
                "UPDATE cloud_sync_queue SET status = 'preparing', updated_at = ?2
                 WHERE id = ?1 AND status = 'pending'",
                params![queue_id, chrono::Utc::now().to_rfc3339()],
            )
            .ok()?;
        transaction.commit().ok()?;

        let content_type = super::sync::content_type(&media_kind, &relative_path).ok()?;
        let object_key = match media_kind.as_str() {
            "image" | "gif" | "video" => format!("library/{asset_id}/original"),
            _ => return None,
        };
        Some(PreparedAssetUpload {
            queue: super::models::CloudSyncQueueItem {
                id: queue_id,
                entity_type: "asset".into(),
                entity_id: asset_id,
                operation: "upsert".into(),
                status: "preparing".into(),
                revision: 1,
                retry_count: 0,
                updated_at: chrono::Utc::now().to_rfc3339(),
                synced_at: None,
                last_error: None,
            },
            object_key,
            source_relative_path: relative_path,
            kind: media_kind,
            content_type,
            size_bytes: u64::try_from(byte_size).ok()?,
            sha256,
        })
    }

    fn set_backfill_status(&self, queue_id: &str, status: &str) -> Result<(), LibraryError> {
        let now = chrono::Utc::now().to_rfc3339();
        self.connection()?.execute(
            "UPDATE cloud_sync_queue SET status = ?2, updated_at = ?3
             WHERE id = ?1 AND status != 'synced'",
            params![queue_id, status, now],
        )?;
        Ok(())
    }

    fn backfill_failure(&self, queue_id: &str, error: &LibraryError) -> Result<(), LibraryError> {
        if matches!(error, LibraryError::CloudSyncHeld) {
            self.hold_claimed_cloud_upload(queue_id)
        } else if is_retryable_cloud_error(error) {
            self.mark_cloud_sync_retry(queue_id, &error.to_string())
        } else {
            self.mark_cloud_sync_failed(queue_id, &error.to_string())
        }
    }

    /// 기존 썸네일 인프라가 만든 웹피 썸네일을 업로드한다. 썸네일이 없는
    /// 비디오(포스터 미준비)는 영구 실패로 처리한다.
    fn upload_backfill_thumbnail(
        &self,
        client: &CloudClient,
        journal: &Journal,
        prepared: &PreparedAssetUpload,
        token: &str,
    ) -> Result<Thumbnail, LibraryError> {
        let thumbnail_path: Option<String> = self
            .connection()?
            .query_row(
                "SELECT thumbnail_relative_path FROM assets WHERE id = ?1",
                [&prepared.queue.entity_id],
                |row| row.get(0),
            )
            .map_err(|_| LibraryError::CloudThumbnailUnavailable)?;
        let Some(thumbnail_path) = thumbnail_path else {
            return Err(LibraryError::CloudThumbnailUnavailable);
        };
        let mut thumbnail = self
            .open_library_media(&thumbnail_path)
            .map_err(|_| LibraryError::CloudThumbnailUnavailable)?;
        if thumbnail.length > thumbnail_upload::MAX_BYTES as u64 {
            return Err(LibraryError::CloudThumbnailUnavailable);
        }
        let mut bytes = Vec::with_capacity(thumbnail.length as usize);
        std::io::Read::read_to_end(
            &mut std::io::Read::take(&mut thumbnail.file, thumbnail_upload::MAX_BYTES as u64 + 1),
            &mut bytes,
        )
        .map_err(|_| LibraryError::CloudThumbnailUnavailable)?;
        thumbnail_upload::upload(client, journal, &prepared.queue.entity_id, bytes, token)
    }

    /// commit 요청 본문: 서버 계약에 맞는 메타데이터 + 분류 관계.
    fn backfill_commit_payload(
        &self,
        prepared: &PreparedAssetUpload,
    ) -> Result<BackfillCommitPayload, LibraryError> {
        let connection = self.connection()?;
        let asset_id = prepared.queue.entity_id.as_str();
        let mut payload = connection
            .query_row(
                // Dimensions come from the local Asset row; duration lives on the video side
                // table, so the subquery yields NULL for images and GIFs. A non-positive value
                // is treated as unknown rather than published as a fabricated measurement.
                "SELECT collected_at, source_published_at, source_url,
                        creator_name, creator_handle, import_source,
                        CASE WHEN width > 0 THEN width END,
                        CASE WHEN height > 0 THEN height END,
                        (SELECT CASE WHEN duration_ms >= 0 THEN duration_ms END
                           FROM video_assets WHERE video_assets.asset_id = assets.id)
                 FROM assets WHERE id = ?1",
                [asset_id],
                |row| {
                    Ok(BackfillCommitPayload {
                        asset_id: asset_id.to_owned(),
                        kind: prepared.kind.clone(),
                        content_type: prepared.content_type.clone(),
                        original_size_bytes: prepared.size_bytes,
                        original_sha256: prepared.sha256.clone(),
                        collected_at: row.get(0)?,
                        source_published_at: row.get(1)?,
                        source_url: row.get(2)?,
                        creator_name: row.get(3)?,
                        creator_handle: row.get(4)?,
                        import_source: row.get(5)?,
                        classification_ids: Vec::new(),
                        width: row.get(6)?,
                        height: row.get(7)?,
                        // SQLite stores this as a signed integer; a negative value is not a real
                        // duration and is treated as unknown rather than converted.
                        duration_ms: row
                            .get::<_, Option<i64>>(8)?
                            .and_then(|value| u64::try_from(value).ok()),
                    })
                },
            )
            .map_err(|_| LibraryError::AssetNotFound)?;
        payload.classification_ids = connection
            .prepare(
                "SELECT classification_id FROM asset_classifications
                 WHERE asset_id = ?1 ORDER BY classification_id",
            )?
            .query_map([asset_id], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(payload)
    }
}

#[derive(Debug)]
pub(crate) enum CloudBackfillError {
    /// 재시도 가능(transport/서버 5xx). 큐는 pending으로 돌아간다.
    Retryable(String, String),
    /// 영구 오류(원본 없음 등). 큐는 failed가 되고 이 자산은 건너뛴다.
    Permanent(String, String),
    /// 큐/DB 수준 오류. 워커 사이클 자체를 중단한다.
    Library(LibraryError),
}

#[cfg(test)]
impl CloudBackfillError {
    pub(crate) fn is_retryable(&self) -> bool {
        matches!(self, CloudBackfillError::Retryable(_, _))
    }
}

impl std::fmt::Display for CloudBackfillError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudBackfillError::Retryable(id, message) => {
                write!(formatter, "{id}: retryable: {message}")
            }
            CloudBackfillError::Permanent(id, message) => {
                write!(formatter, "{id}: permanent: {message}")
            }
            CloudBackfillError::Library(error) => write!(formatter, "library: {error}"),
        }
    }
}

fn classify_backfill_error(asset_id: String, error: &LibraryError) -> CloudBackfillError {
    if matches!(error, LibraryError::CloudSyncHeld) { return CloudBackfillError::Library(LibraryError::CloudSyncHeld); }
    let message = error.to_string();
    if is_retryable_cloud_error(error) {
        CloudBackfillError::Retryable(asset_id, message)
    } else {
        CloudBackfillError::Permanent(asset_id, message)
    }
}

fn prepared_metadata(
    prepared: &PreparedAssetUpload,
) -> super::models::ReplicationPrepareRequest<'_> {
    super::models::ReplicationPrepareRequest {
        asset_id: &prepared.queue.entity_id,
        kind: &prepared.kind,
        content_type: &prepared.content_type,
        size_bytes: prepared.size_bytes,
        sha256: &prepared.sha256,
    }
}

fn commit_payload_wire(
    payload: &BackfillCommitPayload,
    expected_revision: u64,
) -> super::models::ReplicationCommitRequest {
    super::models::ReplicationCommitRequest {
        expected_revision,
        commit_id: uuid::Uuid::new_v4().to_string(),
        asset_id: payload.asset_id.clone(),
        kind: payload.kind.clone(),
        original: super::models::ReplicationVariantPayload {
            object_key: format!("library/{}/original", payload.asset_id),
            content_type: payload.content_type.clone(),
            size_bytes: payload.original_size_bytes,
            sha256: Some(payload.original_sha256.clone()),
        },
        thumbnail_mode: None,
        thumbnail_upload_id: None,
        thumbnail: Some(super::models::ReplicationVariantPayload {
            object_key: format!("library/{}/thumbnail", payload.asset_id),
            content_type: "image/webp".into(),
            size_bytes: 1,
            sha256: None,
        }),
        content_type: payload.content_type.clone(),
        collected_at: payload.collected_at.clone(),
        source_published_at: payload.source_published_at.clone(),
        source_url: payload.source_url.clone(),
        creator_name: payload.creator_name.clone(),
        creator_handle: payload.creator_handle.clone(),
        import_source: payload.import_source.clone(),
        classification_ids: payload.classification_ids.clone(),
        width: payload.width,
        height: payload.height,
        duration_ms: payload.duration_ms,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BackfillCommitPayload {
    pub asset_id: String,
    pub kind: String,
    pub content_type: String,
    pub original_size_bytes: u64,
    pub original_sha256: String,
    pub collected_at: Option<String>,
    pub source_published_at: Option<String>,
    pub source_url: Option<String>,
    pub creator_name: Option<String>,
    pub creator_handle: Option<String>,
    pub import_source: Option<String>,
    pub classification_ids: Vec<String>,
    /// `None` means "not known here" and is omitted from the wire body, so the server keeps
    /// any value it already has.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration_ms: Option<u64>,
}

#[cfg(test)]
#[test]
fn drained_replication_tick_is_read_only() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::open(temp.path()).unwrap();
    let c = library.connection().unwrap();
    c.execute_batch("PRAGMA query_only=ON").unwrap();
    for restricted in [false, true, false] {
        assert!(!Library::cloud_backfill_tick_on(&c, "[]", restricted, false).unwrap());
    }
    assert_eq!(c.total_changes(), 0);
    c.execute_batch(
        "PRAGMA query_only=OFF;
        INSERT INTO cloud_sync_queue(id,entity_type,entity_id,operation,status,revision,updated_at)
        VALUES('failed','asset','missing','upsert','failed',1,'2026');
        PRAGMA query_only=ON;",
    )
    .unwrap();
    let before = c.total_changes();
    assert!(!Library::cloud_backfill_tick_on(&c, "[]", false, false).unwrap());
    assert_eq!(
        c.total_changes(),
        before,
        "an unchanged failure needs no writes either"
    );
}

#[cfg(test)]
impl Library {
    pub(crate) fn legacy_cloud_backfill_progress(&self) -> Result<BackfillProgress, LibraryError> {
        let sync_held = self
            .cloud_sync_config()?
            .api_base_url
            .is_some_and(|endpoint| self.sync_held(&endpoint));
        let connection = self.connection()?;
        let count = |status: &str| -> Result<u64, LibraryError> {
            Ok(connection.query_row(
                "SELECT COUNT(*)
                     FROM cloud_sync_queue AS queue
                     JOIN assets AS asset ON asset.id = queue.entity_id
                     WHERE queue.entity_type = 'asset'
                       AND queue.operation = 'upsert'
                       AND queue.status = ?1
                       AND asset.status = 'normal'
                       AND NOT EXISTS (
                         SELECT 1 FROM cloud_sync_queue AS newer
                         WHERE newer.entity_type = queue.entity_type
                           AND newer.entity_id = queue.entity_id
                           AND newer.operation = queue.operation
                           AND newer.revision > queue.revision
                       )
                       AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                            OR queue.entity_id IN (SELECT asset_id FROM cloud_backfill_scope))",
                [status],
                |row| row.get::<_, i64>(0),
            )? as u64)
        };
        let preparing = count("preparing")?;
        let uploading = count("uploading")?;
        let committing = count("committing")?;
        let last_error = connection
            .query_row(
                "SELECT ?1
                 FROM cloud_sync_queue AS queue
                 JOIN assets AS asset ON asset.id = queue.entity_id
                 WHERE queue.entity_type = 'asset' AND queue.operation = 'upsert'
                   AND queue.last_error IS NOT NULL
                   AND queue.status = 'failed'
                   AND asset.status = 'normal'
                   AND NOT EXISTS (
                     SELECT 1 FROM cloud_sync_queue AS newer
                     WHERE newer.entity_type = queue.entity_type
                       AND newer.entity_id = queue.entity_id
                       AND newer.operation = queue.operation
                       AND newer.revision > queue.revision
                   )
                   AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                        OR queue.entity_id IN (SELECT asset_id FROM cloud_backfill_scope))
                 ORDER BY queue.updated_at DESC, queue.id DESC LIMIT 1",
                [REPLICATION_ITEM_FAILURE_MESSAGE],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let total_assets = connection.query_row(
            "SELECT CASE WHEN EXISTS (SELECT 1 FROM cloud_backfill_scope)
                    THEN (SELECT COUNT(*) FROM cloud_backfill_scope)
                    ELSE (SELECT COUNT(*) FROM assets WHERE status = 'normal') END",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;
        // Authority projections confirm server presence independently of PC uploads.
        // Only add Assets without upsert history: existing queue revisions still decide
        // completion, so a newer pending/failed revision stays visible and synced rows
        // are never counted twice. Import source alone is not evidence of server presence.
        let server_present_without_upsert = connection.query_row(
            "SELECT COUNT(*) FROM assets AS asset
             JOIN asset_authority_state AS authority ON authority.asset_id = asset.id
             WHERE asset.status = 'normal' AND authority.lifecycle = 'normal'
               AND NOT EXISTS (
                 SELECT 1 FROM cloud_sync_queue AS queue
                 WHERE queue.entity_type = 'asset' AND queue.entity_id = asset.id
                   AND queue.operation = 'upsert'
               )
               AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                    OR asset.id IN (SELECT asset_id FROM cloud_backfill_scope))",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64;
        let control_value = connection.query_row(
            "SELECT state FROM cloud_backfill_control WHERE singleton = 1",
            [],
            |row| row.get::<_, String>(0),
        )?;
        let unresolved_replication_item_error = connection.query_row(
            "SELECT EXISTS(
                 SELECT 1
                 FROM cloud_sync_queue AS queue
                 JOIN assets AS asset ON asset.id = queue.entity_id
                 WHERE queue.entity_type = 'asset' AND queue.operation = 'upsert'
                   AND queue.status != 'synced'
                   AND queue.last_error IS NOT NULL
                   AND asset.status = 'normal'
                   AND NOT EXISTS (
                     SELECT 1 FROM cloud_sync_queue AS newer
                     WHERE newer.entity_type = queue.entity_type
                       AND newer.entity_id = queue.entity_id
                       AND newer.operation = queue.operation
                       AND newer.revision > queue.revision
                   )
                   AND (NOT EXISTS (SELECT 1 FROM cloud_backfill_scope)
                        OR queue.entity_id IN (SELECT asset_id FROM cloud_backfill_scope))
             )",
            [],
            |row| row.get::<_, i64>(0),
        )? != 0;
        let queued = count("pending")?;
        let failed = count("failed")?;
        let replication_work_remains = queued + preparing + uploading + committing + failed > 0;
        let mut activity = super::activity::read_activity(&connection)?;
        if let Some(replication) = activity
            .iter_mut()
            .find(|item| item.direction == "replication")
        {
            let resolved_item_error = !unresolved_replication_item_error
                && replication.last_error.as_deref() == Some(REPLICATION_ITEM_FAILURE_MESSAGE);
            // A pass-level failure (it carries a reason code) is only recorded when a pass
            // runs, and a pass runs only when there is work. Once no work remains, no later
            // pass can clear it, so it would stay visible indefinitely.
            let stale_pass_error = !replication_work_remains && replication.last_reason.is_some();
            if resolved_item_error || stale_pass_error {
                replication.last_error = None;
                replication.last_reason = None;
                replication.problems = 0;
            }
        }
        let progress = BackfillProgress {
            control_state: BackfillControlState::from_database(&control_value)?,
            total_assets,
            queued,
            preparing,
            uploading,
            committing,
            completed: count("synced")? + server_present_without_upsert,
            failed,
            active_workers: preparing + uploading + committing,
            last_error,
            activity,
            sync_held,
            replication_enabled: connection.query_row(
                "SELECT cloud_sync_enabled FROM library_settings WHERE singleton = 1",
                [],
                |row| row.get(0),
            )?,
        };
        let remaining =
            progress.queued + progress.preparing + progress.uploading + progress.committing;
        if remaining > 0 {
            let reason = if !progress.replication_enabled {
                Some("동기화 꺼짐")
            } else if progress.control_state == BackfillControlState::Paused {
                Some("일시 정지됨")
            } else if progress.sync_held {
                Some("보내기 보류")
            } else {
                None
            };
            crate::activities::report(
                "cloud-upload",
                "cloud_upload",
                "클라우드 업로드",
                if reason.is_some() {
                    "paused"
                } else {
                    "running"
                },
                progress.completed,
                Some(progress.total_assets),
                Some(format!("{remaining}개 남음")),
                Some("cloud"),
                reason.map(str::to_owned),
                None,
            );
        } else {
            crate::activities::finish("cloud-upload", None);
        }
        if progress.failed > 0 {
            crate::activities::report(
                "cloud-upload-problem",
                "cloud_upload_problem",
                "클라우드 업로드 문제",
                "failed",
                progress.failed,
                None,
                None,
                None,
                None,
                Some(
                    progress
                        .last_error
                        .clone()
                        .unwrap_or_else(|| format!("업로드 실패 {}개", progress.failed)),
                ),
            );
        } else {
            crate::activities::clear_dismissed("cloud-upload-problem");
        }
        Ok(progress)
    }
}
