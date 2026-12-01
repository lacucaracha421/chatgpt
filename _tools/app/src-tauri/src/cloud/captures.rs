use std::{fs, io, path::Path, path::PathBuf};

use rusqlite::OptionalExtension;
use uuid::Uuid;

use super::{
    client::CloudClient,
    failure::CloudFailureReason,
    models::{
        ClassificationAssignment, ClassificationRole, ClassificationSnapshotPublish,
        RemoteCapture, RemoteCaptureKind, SavedXMediaSnapshotPublish,
    },
};
use crate::library::{
    credential,
    error::LibraryError,
    models::{ImportSource, IngestMediaRequest, IngestOutcome},
    Library,
};

/// 클라우드 캡처 수신함(원격 → 로컬) 폴 한 번의 결과 요약. 로컬 → 클라우드
/// `cloud_sync_queue` 동기화와는 무관하다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CloudCaptureSyncResult {
    /// 이번 폴에서 실제 처리 대상으로 삼은 유효한 pending capture 수.
    /// malformed 기록은 포함하지 않는다. 25건 상한도 이 값 기준.
    pub attempted: u32,
    /// 최종 acknowledge까지 성공한 수. 신규 Added, ExactDuplicate,
    /// 이전 실행에서 이미 로컬 import돼 ack만 재시도한 경우를 포함한다.
    pub acknowledged: u32,
    /// 다운로드·ingest·acknowledge 오류로 이번 폴에서 완료되지 못한 수. 원격 pending 유지.
    pub failed: u32,
    /// 유사 이미지 검토로 acknowledge하지 않고 pending에 남긴 수.
    pub review_pending: u32,
    /// Newly added Assets in this poll.
    pub added: u32,
    /// Newly added video Assets; used to trigger normal video preparation.
    pub video_added: u32,
    /// ExactDuplicate outcomes whose classification membership actually changed.
    pub classification_changed: u32,
}

/// 캡처 다운로드 상한. 이미지는 수집 파이프라인의 상한을 따르고,
/// 영상은 확장 API의 원격 영상 상한을 따른다.
const MAX_CAPTURE_IMAGE_BYTES: u64 = crate::library::ingestion::MAX_IMAGE_BYTES;
const MAX_CAPTURE_VIDEO_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// 한 건의 캡처를 완전히 소비한 결과. Imported는 로컬 수집 확정 + 원격
/// acknowledge까지 끝난 경우다.
enum ConsumedCapture {
    Added { video: bool },
    ExactDuplicate { classification_changed: bool },
    ReviewPending,
}

#[derive(Clone, Copy)]
enum CloudMetadataKind {
    Classifications,
    SavedX,
    Albums,
}

impl CloudMetadataKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Classifications => "classifications",
            Self::SavedX => "saved_x",
            Self::Albums => "albums",
        }
    }
}

impl Library {
    /// 한 번의 폴에서 처리 시도하는 pending capture 상한.
    const MAX_CAPTURES_PER_SYNC: usize = 25;

    /// 클라우드 캡처 수신함에서 pending capture 목록을 한 번 받아 최대
    /// `MAX_CAPTURES_PER_SYNC`건까지 순차적으로 수집한다. 성공한 캡처만 원격에서
    /// imported로 표시한다. 방향은 클라우드 → 로컬이며 `cloud_sync_queue`(로컬 →
    /// 클라우드)와 상태를 공유하지 않는다.
    pub(crate) fn sync_next_cloud_capture(&self, on_ingested: &(dyn Fn(&IngestOutcome) + Sync)) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.ensure_cloud_send()?;
        if !self.cloud_capture_enabled()? {
            // The metadata replica remains independent of receiving captures.
            if self.cloud_sync_config()?.enabled { return self.sync_configured_cloud_capture(on_ingested); }
            return Ok(CloudCaptureSyncResult::default());
        }
        self.begin_cloud_activity("capture")?;
        let result = self.sync_configured_cloud_capture(on_ingested);
        let (processed, problems, error, reason) = match &result {
            Err(LibraryError::CloudSyncHeld) => (0, 0, None, None),
            Ok(summary) => (u64::from(summary.acknowledged), u64::from(summary.failed + summary.review_pending),
                if summary.failed > 0 { Some("수신하지 못한 자료가 있습니다. 서버 연결을 확인한 뒤 다시 시도해 주세요.") }
                else if summary.review_pending > 0 { Some("유사 자료 검토를 완료해 주세요.") } else { None },
                None),
            Err(error) => (0, 1, Some("수신 연결을 확인하지 못했습니다. 서버 주소·연결 키와 네트워크를 확인해 주세요."),
                Some(CloudFailureReason::from_error(error))),
        };
        self.finish_cloud_activity_with("capture", processed, problems, error, reason)?;
        result
    }

    fn sync_configured_cloud_capture(&self, on_ingested: &(dyn Fn(&IngestOutcome) + Sync)) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.sync_configured_cloud_capture_with(on_ingested, &crate::library::credential_broker::broker())
    }

    /// The capture poll against a caller-supplied credential broker.
    ///
    /// Production always passes the process-session broker; tests pass one over a fake
    /// backend so the keyring-lock scenario is driven deterministically instead of by
    /// locking a real desktop keyring.
    pub(crate) fn sync_configured_cloud_capture_with<B: credential::CredentialBackend>(
        &self,
        on_ingested: &(dyn Fn(&IngestOutcome) + Sync),
        broker: &crate::library::credential_broker::CredentialBroker<B>,
    ) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.ensure_cloud_send()?;
        let config = self.cloud_sync_config()?;
        let base_url = config
            .api_base_url
            .ok_or(LibraryError::InvalidCloudSyncConfig)?;
        let result = (|| {
            let token = broker.credential(credential::CredentialTarget::CloudApi)?;
            let client = self.cloud_client(&base_url)?;
            self.sync_next_cloud_capture_cycle_with_progress(&client, token.expose(), on_ingested)
        })();
        if let Err(error) = &result {
            if matches!(error, LibraryError::CloudSyncHeld) { return result; }
            broker.invalidate_on_auth_rejection(credential::CredentialTarget::CloudApi, error);
            if config.enabled {
                self.record_cloud_metadata_activity_with(
                    Some("모바일 기록을 전송하지 못했습니다. 서버 연결을 확인해 주세요."),
                    Some(CloudFailureReason::from_error(error)),
                )?;
            }
        }
        result
    }

    #[cfg(test)]
    pub(super) fn sync_next_cloud_capture_cycle_with(
        &self, client: &CloudClient, token: &str,
    ) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.sync_next_cloud_capture_cycle_with_progress(client, token, &|_| {})
    }

    fn sync_next_cloud_capture_cycle_with_progress(
        &self,
        client: &CloudClient,
        token: &str,
        on_ingested: &(dyn Fn(&IngestOutcome) + Sync),
    ) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.ensure_send_to(client.base())?;
        client.ensure_send()?;
        let result = if self.cloud_capture_enabled()? { self.sync_next_cloud_capture_with_progress(client, token, on_ingested)? } else { CloudCaptureSyncResult::default() };
        if !self.cloud_sync_config()?.enabled { return Ok(result); }
        self.publish_due_cloud_metadata_with(client, token, true)?;
        Ok(result)
    }

    /// The native publication tick's metadata lane: the same snapshots the capture poll
    /// publishes, so they no longer wait for a capture poll that now rests while the
    /// capture inbox is quiet. A cheap local check comes first; the credential and the
    /// network are touched only when a snapshot is due. Claims are atomic, so running
    /// beside the capture poll never publishes one generation twice.
    pub(crate) fn publish_due_cloud_metadata(&self, endpoint: &str) -> Result<(), LibraryError> {
        self.ensure_send_to(endpoint)?;
        let config = self.cloud_sync_config()?;
        if !config.enabled || config.api_base_url.as_deref() != Some(endpoint) {
            return Ok(());
        }
        let client = self.cloud_client(endpoint)?;
        let due: bool = self.connection()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM cloud_metadata_publication_state
             WHERE (generation<>published_generation OR endpoint<>?1) AND retry_after<=?2)",
            rusqlite::params![client.capture_endpoint(), chrono::Utc::now().timestamp()],
            |row| row.get(0),
        )?;
        if !due {
            return Ok(());
        }
        let token = crate::library::credential_broker::broker()
            .credential(credential::CredentialTarget::CloudApi)?;
        self.publish_due_cloud_metadata_with(&client, token.expose(), false)
            .map(|_| ())
    }

    /// Publish every changed mobile read snapshot. The generation lives in the database, so
    /// a restart never repeats a snapshot already published. Returns whether any was due;
    /// the activity record is written when one was, or always with `record_idle`.
    fn publish_due_cloud_metadata_with(
        &self,
        client: &CloudClient,
        token: &str,
        record_idle: bool,
    ) -> Result<bool, LibraryError> {
        self.ensure_send_to(client.base())?;
        client.ensure_send()?;
        // 수집 폴과 같은 주기로 변경된 모바일 읽기 스냅샷만 게시한다. 세대는
        // DB에 남으므로 재시작 후에도 이미 게시한 전체 스냅샷을 반복하지 않는다.
        let mut attempted = false;
        let mut publish_failed = false;
        // The first publication failure's reason, so the durable record names a cause
        // rather than reporting only that something failed.
        let mut metadata_failure: Option<CloudFailureReason> = None;
        for kind in [
            CloudMetadataKind::Classifications,
            CloudMetadataKind::SavedX,
            CloudMetadataKind::Albums,
        ] {
            let Some(generation) = self.claim_cloud_metadata_publication(
                kind,
                client.capture_endpoint(),
            )? else {
                continue;
            };
            attempted = true;
            let publish = match kind {
                // After Classification authority adoption the legacy snapshot lane is
                // fenced server-side (`PUT /v1/classifications` calls the shared
                // `fence_legacy_write` once the domain is active), and the Classification
                // outbox/change protocol owns shared Classification state. The handoff is
                // therefore to *consume* the old generation locally instead of sending a
                // request that can only be rejected: migration 0076's dirty triggers still
                // fire — including for a remote apply, and including for the changes the
                // authority itself applies — and an un-consumed generation would retry the
                // fenced endpoint forever and report a permanent publication failure.
                //
                // Triggers, the publication state table and the legacy server route all
                // remain; their retirement is later work.
                CloudMetadataKind::Classifications => {
                    if self.classification_authority_adopted()? {
                        Ok(())
                    } else {
                        self.publish_classification_snapshot_with(client, token)
                    }
                }
                CloudMetadataKind::SavedX => {
                    self.publish_saved_x_media_snapshot_with(client, token)
                }
                // After Album authority adoption the legacy snapshot lane is fenced
                // server-side, and the Album outbox/change protocol owns shared Album
                // state. 2B's handoff is therefore to *consume* the old generation
                // locally instead of sending a request that can only be rejected:
                // migration 0076's dirty triggers still fire — including for a remote
                // apply — and an un-consumed generation would retry the fenced endpoint
                // forever and report a permanent publication failure.
                CloudMetadataKind::Albums => {
                    if self.album_authority_adopted()? {
                        Ok(())
                    } else {
                        self.publish_album_replica_with(client, token)
                    }
                }
            };
            match publish {
                Ok(()) => self.ack_cloud_metadata_publication(
                    kind,
                    client.capture_endpoint(),
                    generation,
                )?,
                Err(error) => {
                    publish_failed = true;
                    if matches!(error, LibraryError::CloudSyncHeld) { return Err(error); }
                    // A refusal is definitive: drop the cached credential so the next
                    // cycle re-reads the store instead of resending a rejected bearer.
                    // A timeout or 5xx is not a refusal and leaves the cache alone.
                    crate::library::credential_broker::broker()
                        .invalidate_on_auth_rejection(credential::CredentialTarget::CloudApi, &error);
                    if metadata_failure.is_none() {
                        metadata_failure = Some(CloudFailureReason::from_error(&error));
                    }
                    eprintln!("cloud {} publish: {error}", kind.as_str());
                }
            }
        }
        if attempted || record_idle {
            self.record_cloud_metadata_activity_with(
                publish_failed.then_some("모바일 분류·수집 기록을 전송하지 못했습니다. 서버 연결을 확인해 주세요."),
                publish_failed.then_some(metadata_failure).flatten(),
            )?;
        }
        Ok(attempted)
    }

    fn claim_cloud_metadata_publication(
        &self,
        kind: CloudMetadataKind,
        endpoint: &str,
    ) -> Result<Option<i64>, LibraryError> {
        let connection = self.connection()?;
        connection.execute(
            "UPDATE cloud_metadata_publication_state
             SET endpoint=?2,published_generation=0,retry_after=0
             WHERE kind=?1 AND endpoint<>?2",
            rusqlite::params![kind.as_str(), endpoint],
        )?;
        let now = chrono::Utc::now().timestamp();
        let generation = connection.query_row(
            "SELECT generation FROM cloud_metadata_publication_state
             WHERE kind=?1 AND generation<>published_generation AND retry_after<=?2",
            rusqlite::params![kind.as_str(), now],
            |row| row.get::<_, i64>(0),
        ).optional()?;
        let Some(generation) = generation else { return Ok(None); };
        let claimed = connection.execute(
            "UPDATE cloud_metadata_publication_state SET retry_after=?3
             WHERE kind=?1 AND generation=?2 AND generation<>published_generation
               AND retry_after<=?4",
            rusqlite::params![kind.as_str(), generation, now + 60, now],
        )?;
        Ok((claimed == 1).then_some(generation))
    }

    fn ack_cloud_metadata_publication(
        &self,
        kind: CloudMetadataKind,
        endpoint: &str,
        generation: i64,
    ) -> Result<(), LibraryError> {
        self.connection()?.execute(
            "UPDATE cloud_metadata_publication_state
             SET published_generation=MAX(published_generation,?3),retry_after=0
             WHERE kind=?1 AND endpoint=?2",
            rusqlite::params![kind.as_str(), endpoint, generation],
        )?;
        Ok(())
    }

    pub(crate) fn create_extension_pairing(&self) -> Result<super::models::ExtensionPairingResponse, LibraryError> {
        self.ensure_cloud_send()?;
        let config = self.cloud_sync_config()?;
        let base_url = config.api_base_url.ok_or(LibraryError::InvalidCloudSyncConfig)?;
        let token = crate::library::credential::read_cloud_api_token_os()?;
        self.cloud_client(&base_url)?.create_extension_pairing(token.expose())
    }

    pub(crate) fn test_cloud_capture_connection(&self) -> Result<u32, LibraryError> {
        let config = self.cloud_sync_config()?;
        let base_url = config.api_base_url.ok_or(LibraryError::InvalidCloudSyncConfig)?;
        let token = crate::library::credential::read_cloud_api_token_os()?;
        let client = self.cloud_client(&base_url)?;
        Ok(client.list_pending_captures(token.expose())?.len() as u32)
    }

    /// 현재 분류 상태의 authority-ready v2 스냅샷을 VPS staging에 게시한다.
    /// 게시 실패는 수집 폴을 막지 않으며, 실제 authority activation은 별도 단계다.
    fn publish_classification_snapshot_with(
        &self,
        client: &CloudClient,
        token: &str,
    ) -> Result<(), LibraryError> {
        const SNAPSHOT_VERSION: i64 = 2;
        let (entries, assignments, roles) = {
            let mut connection = self.connection()?;
            let transaction = connection.transaction()?;
            let entries = crate::library::list_classifications_in(&transaction)?;
            // Canonical assignment intentionally has no Asset-status predicate: trash
            // retains its Classification so restore returns to the same folder.
            let assignments = transaction
                .prepare(
                    "SELECT asset_id,classification_id FROM asset_classifications
                     ORDER BY asset_id,classification_id",
                )?
                .query_map([], |row| {
                    Ok(ClassificationAssignment {
                        asset_id: row.get(0)?,
                        classification_id: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let roles = transaction
                .prepare(
                    "SELECT role,classification_id FROM classification_roles
                     ORDER BY role",
                )?
                .query_map([], |row| {
                    Ok(ClassificationRole {
                        role: row.get(0)?,
                        classification_id: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            transaction.commit()?;
            (entries, assignments, roles)
        };
        let published_at = chrono::Utc::now().to_rfc3339();
        client.publish_classification_snapshot(
            token,
            &ClassificationSnapshotPublish {
                snapshot_version: SNAPSHOT_VERSION,
                entries: &entries,
                assignments: &assignments,
                roles: &roles,
                published_at: &published_at,
            },
        )
    }

    fn publish_saved_x_media_snapshot_with(
        &self,
        client: &CloudClient,
        token: &str,
    ) -> Result<(), LibraryError> {
        let keys = self.saved_x_media_keys()?;
        client.publish_saved_x_media_snapshot(token, &SavedXMediaSnapshotPublish { keys: &keys })
    }

    #[cfg(test)]
    pub(super) fn sync_next_cloud_capture_with(
        &self, client: &CloudClient, token: &str,
    ) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.sync_next_cloud_capture_with_progress(client, token, &|_| {})
    }

    pub(super) fn sync_next_cloud_capture_with_progress(
        &self,
        client: &CloudClient,
        token: &str,
        on_ingested: &(dyn Fn(&IngestOutcome) + Sync),
    ) -> Result<CloudCaptureSyncResult, LibraryError> {
        self.ensure_send_to(client.base())?;
        client.ensure_send()?;
        // 한 번의 폴에서 상한까지 소진한다. 로컬 상태/커서 선별 후 다운로드·디코드·ACK는
        // 제한된 워커 풀로 병렬 처리하고, 한 건의 오류가 이후 캡처를 막지 않게 한다.
        let endpoint = client.capture_endpoint();
        let cursor: Option<String> = self.connection()?.query_row(
            "SELECT after_id FROM cloud_capture_poll_cursor WHERE endpoint=?1", [endpoint], |r| r.get(0)).optional()?;
        crate::activities::Job::run("capture-fetch", "capture_fetch", "캡처 받기", None, |activity| {
        let captures = client.list_pending_captures_after(token, cursor.as_deref())?;
        let total = captures.len() as u64;
        activity.progress(0, Some(total), None);
        if captures.is_empty() && cursor.is_some() {
            // The end of the inbox. Deferred captures behind the cursor are read from the start
            // by the next poll (they wait at least a minute anyway), not by a second full read
            // now: most polls of an idle inbox would otherwise cost two requests.
            self.connection()?.execute("DELETE FROM cloud_capture_poll_cursor WHERE endpoint=?1", [endpoint])?;
        }
        enum CaptureWork {
            AckOnly(RemoteCapture),
            Consume(RemoteCapture),
        }
        let mut result = CloudCaptureSyncResult::default();
        let mut work_items: Vec<CaptureWork> = Vec::new();
        for payload in captures {
            if !self.cloud_capture_enabled()? { break; }
            if result.attempted >= Self::MAX_CAPTURES_PER_SYNC as u32 {
                break;
            }
            // Advance even past malformed/temporarily deferred entries. Cursor and
            // retry windows survive restarts and belong to this server endpoint.
            self.connection()?.execute("INSERT INTO cloud_capture_poll_cursor(endpoint,after_id) VALUES(?1,?2) ON CONFLICT(endpoint) DO UPDATE SET after_id=excluded.after_id", rusqlite::params![endpoint, payload.id])?;
            let capture = match RemoteCapture::try_from(payload) {
                Ok(capture) => capture,
                Err(error) => {
                    // malformed 기록은 건너뛰고 다음 캡처를 계속 처리한다.
                    eprintln!("cloud capture: skipping malformed record: {error}");
                    continue;
                }
            };
            let review: Option<(String, Option<String>)> = self.connection()?.query_row(
                "SELECT r.status, CASE WHEN r.decision='keep_existing' THEN r.existing_asset_id ELSE r.candidate_asset_id END FROM cloud_capture_reviews c JOIN similarity_reviews r ON r.id=c.review_id WHERE c.endpoint=?1 AND c.capture_id=?2",
                rusqlite::params![endpoint,capture.id], |r| Ok((r.get(0)?,r.get(1)?))).optional()?;
            if let Some((status, asset_id)) = review {
                if status != "resolved" { result.attempted += 1; result.review_pending += 1; continue; }
                // An explicit review disposition is terminal, including Keep existing.
                // Retrying the download would recreate the rejected candidate forever.
                if let Some(id) = &asset_id {
                    self.store_capture_image_text(id, capture.image_text.as_ref());
                }
                self.mark_cloud_capture_imported(&capture.id,"imported",asset_id.as_deref(),&chrono::Utc::now().to_rfc3339())?;
            }
            let now = chrono::Utc::now().timestamp();
            let deferred: bool = self.connection()?.query_row("SELECT EXISTS(SELECT 1 FROM cloud_capture_retry WHERE endpoint=?1 AND capture_id=?2 AND retry_after>?3)", rusqlite::params![endpoint,capture.id,now], |r| r.get(0))?;
            if deferred && !self.cloud_capture_imported(&capture.id)? { continue; }
            let already_imported = self.cloud_capture_imported(&capture.id)?;
            // ACK-only retries are cheap and must remain immediately retryable.
            if !already_imported {
                self.connection()?.execute("INSERT INTO cloud_capture_retry(endpoint,capture_id,retry_after) VALUES(?1,?2,?3) ON CONFLICT(endpoint,capture_id) DO UPDATE SET retry_after=excluded.retry_after", rusqlite::params![endpoint,capture.id,now+60])?;
            }
            result.attempted += 1;
            if already_imported {
                work_items.push(CaptureWork::AckOnly(capture));
            } else {
                work_items.push(CaptureWork::Consume(capture));
            }
        }
        // Two captures of the same media/source in one poll must apply in arrival order
        // so later metadata, image_text, or classification updates win deterministically.
        let mut prev_by_source = std::collections::HashMap::<String, usize>::new();
        let mut prev_by_object = std::collections::HashMap::<String, usize>::new();
        let mut depends_on = Vec::<Option<usize>>::with_capacity(work_items.len());
        for (i, item) in work_items.iter().enumerate() {
            let cap = match item {
                CaptureWork::AckOnly(c) | CaptureWork::Consume(c) => c,
            };
            let dep_s = cap
                .source_url
                .as_ref()
                .and_then(|url| prev_by_source.insert(url.clone(), i));
            let dep_o = prev_by_object.insert(cap.object_key.clone(), i);
            depends_on.push(dep_s.into_iter().chain(dep_o).max());
        }
        let finished: Vec<(std::sync::Mutex<bool>, std::sync::Condvar)> = (0..work_items.len())
            .map(|_| (std::sync::Mutex::new(false), std::sync::Condvar::new()))
            .collect();
        struct MarkFinished<'a>(&'a (std::sync::Mutex<bool>, std::sync::Condvar));
        impl Drop for MarkFinished<'_> {
            fn drop(&mut self) {
                let mut done = self.0 .0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                *done = true;
                self.0 .1.notify_all();
            }
        }
        let workers = if crate::workload::is_restricted() { 2 } else { 4 }.min(work_items.len());
        let next = std::sync::atomic::AtomicUsize::new(0);
        let done_count = std::sync::atomic::AtomicU64::new(u64::from(result.review_pending));
        let summary = std::sync::Mutex::new(result);
        let activity_lock = std::sync::Mutex::new(activity);
        let run_worker = || {
            loop {
                let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(item) = work_items.get(index) else { break };
                let _mark = MarkFinished(&finished[index]);
                if let Some(prev) = depends_on[index] {
                    let mut guard = finished[prev]
                        .0
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    while !*guard {
                        guard = finished[prev]
                            .1
                            .wait(guard)
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                    }
                }
                if !self.cloud_capture_enabled().unwrap_or(false) {
                    continue;
                }
                match item {
                    CaptureWork::AckOnly(capture) => {
                        if capture.image_text.is_some() {
                            if let Ok(Some(id)) = self
                                .connection()
                                .and_then(|conn| {
                                    conn.query_row(
                                        "SELECT asset_id FROM cloud_capture_imports WHERE capture_id=?1",
                                        [&capture.id],
                                        |row| row.get::<_, Option<String>>(0),
                                    )
                                    .optional()
                                    .map(|v| v.flatten())
                                    .map_err(Into::into)
                                })
                            {
                                self.store_capture_image_text(&id, capture.image_text.as_ref());
                            }
                        }
                        let imported_at = chrono::Utc::now().to_rfc3339();
                        let ack = client
                            .acknowledge_capture_imported(&capture.id, token, &imported_at)
                            .and_then(|_| self.mark_cloud_capture_acknowledged(&capture.id));
                        let mut guard = summary.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        match ack {
                            Ok(()) => guard.acknowledged += 1,
                            Err(error) => {
                                guard.failed += 1;
                                eprintln!("cloud capture {} ACK: {error}", capture.id);
                            }
                        }
                    }
                    CaptureWork::Consume(capture) => {
                        let outcome = self.consume_cloud_capture(client, token, capture, on_ingested);
                        let mut guard = summary.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                        match outcome {
                            Ok(ConsumedCapture::Added { video }) => {
                                guard.acknowledged += 1;
                                guard.added += 1;
                                if video {
                                    guard.video_added += 1;
                                }
                            }
                            Ok(ConsumedCapture::ExactDuplicate { classification_changed }) => {
                                guard.acknowledged += 1;
                                if classification_changed {
                                    guard.classification_changed += 1;
                                }
                            }
                            Ok(ConsumedCapture::ReviewPending) => guard.review_pending += 1,
                            Err(error) => {
                                // 한 건의 실패가 이후 캡처를 막지 않는다. 재시도 가능
                                // 오류라도 다음 캡처로 넘어가고, 문제의 원인은 로그로 남긴다.
                                guard.failed += 1;
                                eprintln!("cloud capture {}: {error}", capture.id);
                            }
                        }
                    }
                }
                let done = done_count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if let Ok(act) = activity_lock.lock() {
                    act.progress(done, Some(total), None);
                }
            }
        };
        if workers <= 1 {
            run_worker();
        } else {
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    scope.spawn(run_worker);
                }
            });
        }
        let result = summary.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.connection()?.execute("DELETE FROM cloud_capture_retry WHERE retry_after <= ?1", [chrono::Utc::now().timestamp()])?;
        if let Ok(act) = activity_lock.lock() {
            act.progress(result.attempted as u64, Some(total), None);
        }
        Ok(result)
        })
    }

    fn consume_cloud_capture(
        &self,
        client: &CloudClient,
        token: &str,
        capture: &RemoteCapture,
        on_ingested: &(dyn Fn(&IngestOutcome) + Sync),
    ) -> Result<ConsumedCapture, LibraryError> {
        let maximum_bytes = match capture.media_kind {
            RemoteCaptureKind::Image | RemoteCaptureKind::AnimatedGif => MAX_CAPTURE_IMAGE_BYTES,
            RemoteCaptureKind::Video => MAX_CAPTURE_VIDEO_BYTES,
        };
        let ticket = client.capture_download_ticket(&capture.id, token)?;
        let staging_directory = self.root().join("assets").join(".staging");
        fs::create_dir_all(&staging_directory)
            .map_err(|_| LibraryError::CloudCaptureStagingFailed)?;
        let temporary_path = staging_directory.join(format!(
            "remote-capture-{}.{}",
            Uuid::new_v4(),
            capture_extension(capture)?
        ));
        let downloaded_bytes =
            client.download_capture_media(&ticket, &temporary_path, maximum_bytes);
        let temporary = TemporaryCaptureDownload::new(temporary_path);
        let downloaded_bytes = downloaded_bytes?;
        if downloaded_bytes == 0 {
            return Err(LibraryError::InvalidCloudResponse);
        }
        let outcome = self.ingest_capture_media(capture, temporary.path())?;
        // Publish after the local commit, before ACK and remaining downloads.
        on_ingested(&outcome);
        // ingest_media는 성공 시 staging 파일을 library로 이동시키므로
        // TemporaryCaptureDownload의 Drop 정리는 NotFound를 조용히 지나간다.
        drop(temporary);
        let (status, asset_id, consumed) = match &outcome {
            IngestOutcome::Added { asset } => (
                "imported",
                Some(asset.id.clone()),
                ConsumedCapture::Added { video: capture.media_kind == RemoteCaptureKind::Video },
            ),
            IngestOutcome::ExactDuplicate {
                existing_asset_id, classification_changed, ..
            } => (
                "imported",
                Some(existing_asset_id.clone()),
                ConsumedCapture::ExactDuplicate { classification_changed: *classification_changed },
            ),
            IngestOutcome::ReviewPending { review_id } => {
                self.connection()?.execute("INSERT INTO cloud_capture_reviews(endpoint,capture_id,review_id) VALUES(?1,?2,?3) ON CONFLICT(endpoint,capture_id) DO UPDATE SET review_id=excluded.review_id", rusqlite::params![client.capture_endpoint(),capture.id,review_id])?;
                // 유사 이미지 검토는 로컬 확정이 아니다. 원격은 imported로 만들지 않고
                // 다음 폴에서 다시 시도한다.
                return Ok(ConsumedCapture::ReviewPending);
            }
        };
        let imported_at = chrono::Utc::now().to_rfc3339();
        // 로컬 수집 확정을 먼저 기록한다. ack 실패 시 다음 폴이 이 기록으로
        // 중복 수집 없이 ack만 재시도할 수 있다. ack가 영원히 실패하면
        // 로컬은 이미 온전하고 원격 pending이 남는 쪽이 안전하다.
        self.mark_cloud_capture_imported(&capture.id, status, asset_id.as_deref(), &imported_at)?;
        client.acknowledge_capture_imported(&capture.id, token, &imported_at)?;
        self.mark_cloud_capture_acknowledged(&capture.id)?;
        Ok(consumed)
    }

    fn ingest_capture_media(
        &self,
        capture: &RemoteCapture,
        source_path: &Path,
    ) -> Result<IngestOutcome, LibraryError> {
        let request = self.capture_ingest_request(capture, source_path)?;
        let outcome = self.ingest_media(request)?;
        let asset_id = match &outcome {
            IngestOutcome::Added { asset } => Some(asset.id.as_str()),
            IngestOutcome::ExactDuplicate {
                existing_asset_id, ..
            } => Some(existing_asset_id.as_str()),
            IngestOutcome::ReviewPending { .. } => None,
        };
        if let Some(id) = asset_id {
            self.store_capture_image_text(id, capture.image_text.as_ref());
        }
        Ok(outcome)
    }

    fn capture_ingest_request(
        &self,
        capture: &RemoteCapture,
        source_path: &Path,
    ) -> Result<IngestMediaRequest, LibraryError> {
        // object key와 캡처 ID만 경로 재료로 쓴다. 원격 원본 파일명은 신뢰하지 않는다.
        let source_url = capture.source_url.as_deref().filter(|value| {
            url::Url::parse(value).ok().is_some_and(|url|
                url.scheme() == "https" && url.host_str().is_some()
                && url.username().is_empty() && url.password().is_none() && url.fragment().is_none())
        });
        let creator_url = source_url.and_then(capture_creator_url);
        let creator_handle = capture.creator_handle.clone().or_else(|| {
            creator_url.as_deref().and_then(|url| {
                url::Url::parse(url)
                    .ok()
                    .and_then(|parsed| x_creator_handle(&parsed))
            })
        });
        Ok(IngestMediaRequest {
            source_path: source_path.to_path_buf(),
            classification_id: self.valid_capture_classification_id(capture)?,
            source_url: source_url.map(str::to_string),
            collected_at: Some(capture.created_at.clone()),
            replace_duplicate_metadata: false,
            source_published_at: capture
                .source_published_at
                .clone()
                .filter(|value| chrono::DateTime::parse_from_rfc3339(value).is_ok()),
            creator_name: None,
            creator_handle,
            creator_url,
            import_source: ImportSource::BrowserExtension,
            import_batch_id: Uuid::new_v4().to_string(),
        })
    }

    fn valid_capture_classification_id(
        &self,
        capture: &RemoteCapture,
    ) -> Result<Option<String>, LibraryError> {
        let Some(classification_id) = capture.classification_id.as_deref() else {
            return Ok(None);
        };
        let exists = self.connection()?.query_row(
            "SELECT 1 FROM classification_entries WHERE id = ?1 LIMIT 1",
            [classification_id],
            |_| Ok(()),
        ).optional()?.is_some();
        Ok(exists.then(|| classification_id.to_owned()))
    }
}

impl Library {
    /// 이전 실행에서 이미 로컬 수집이 끝난 캡처인지 확인한다.
    pub(crate) fn cloud_capture_imported(&self, capture_id: &str) -> Result<bool, LibraryError> {
        let status: Option<String> = self
            .connection()?
            .query_row(
                "SELECT status FROM cloud_capture_imports WHERE capture_id = ?1
                 AND status IN ('imported', 'acknowledged')",
                [capture_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(status.is_some())
    }

    pub(crate) fn mark_cloud_capture_imported(
        &self,
        capture_id: &str,
        status: &str,
        asset_id: Option<&str>,
        imported_at: &str,
    ) -> Result<(), LibraryError> {
        if capture_id.trim().is_empty() {
            return Err(LibraryError::InvalidCloudCaptureRecord);
        }
        self.connection()?.execute(
            "INSERT INTO cloud_capture_imports (capture_id, status, asset_id, imported_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(capture_id) DO UPDATE SET status = ?2, asset_id = ?3",
            rusqlite::params![capture_id, status, asset_id, imported_at],
        )?;
        Ok(())
    }

    pub(crate) fn mark_cloud_capture_acknowledged(
        &self,
        capture_id: &str,
    ) -> Result<(), LibraryError> {
        self.connection()?.execute(
            "UPDATE cloud_capture_imports SET status = 'acknowledged' WHERE capture_id = ?1",
            [capture_id],
        )?;
        Ok(())
    }
}

/// staging 경로의 접미사는 미디어 종류에서 온다. 원격 파일명은 확장자로도 쓰지 않는다.
fn capture_extension(capture: &RemoteCapture) -> Result<&'static str, LibraryError> {
    let from_content_type = capture
        .content_type
        .as_deref()
        .and_then(|value| match value {
            "image/png" => Some("png"),
            "image/jpeg" => Some("jpg"),
            "image/webp" => Some("webp"),
            "image/gif" => Some("gif"),
            "video/mp4" => Some("mp4"),
            "video/webm" => Some("webm"),
            _ => None,
        });
    match capture.media_kind {
        RemoteCaptureKind::Image => Ok(from_content_type.unwrap_or("png")),
        RemoteCaptureKind::AnimatedGif => Ok("gif"),
        RemoteCaptureKind::Video => Ok(from_content_type.unwrap_or("mp4")),
    }
}

fn capture_creator_url(source_url: &str) -> Option<String> {
    let parsed = url::Url::parse(source_url).ok()?;
    let handle = x_creator_handle(&parsed)?;
    Some(format!("https://x.com/{handle}"))
}

fn x_creator_handle(url: &url::Url) -> Option<String> {
    if !matches!(url.host_str(), Some("x.com" | "twitter.com")) {
        return None;
    }
    let mut segments = url.path_segments()?;
    let handle = segments.next()?;
    let status = segments.next()?;
    if handle.is_empty() || handle.eq_ignore_ascii_case("i") || status != "status" {
        return None;
    }
    Some(handle.to_string())
}

struct TemporaryCaptureDownload {
    path: PathBuf,
}

impl TemporaryCaptureDownload {
    fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TemporaryCaptureDownload {
    fn drop(&mut self) {
        // 삭제 실패는 치명적이지 않다. 남은 임시 파일은 라이브러리 자산이 아니다.
        let _ =
            fs::remove_file(&self.path).is_err_and(|error| error.kind() != io::ErrorKind::NotFound);
    }
}
