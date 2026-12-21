use super::MemoEditor;
use crate::{
    BackfillControlState as Control,
    library::{Library, error::LibraryError},
};
use serde_json::{json, Value};

fn error(err: LibraryError) -> &'static str {
    match err {
        LibraryError::CloudSyncHeld => "서버 보내기 보류 중",
        LibraryError::CloudUnauthorized => "서버 연결 키 확인 필요",
        _ => "업로드 대기열 확인 실패 · 라이브러리와 연결 설정 확인 필요",
    }
}
fn check(lib: &Library) -> Result<Value, &'static str> {
    let mut report = lib.preflight_full_library().map_err(error)?;
    // Never move file names and source URLs from the report into the UI.
    report.assets.clear();
    Ok(json!(report))
}
impl MemoEditor {
    pub fn pc_uploads(
        &self,
        op: &str,
        expected: &Value,
        online: bool,
    ) -> Result<Value, &'static str> {
        let lib = &self.0;
        let library = lib.library_id().map_err(error)?;
        let config = lib.cloud_sync_config().map_err(error)?;
        let endpoint = config.api_base_url.unwrap_or_default();
        let initial = lib.cloud_backfill_control_state().map_err(error)?;
        let mut report = expected["report"].clone();
        let mut note = String::new();
        if !matches!(op, "load" | "check" | "poll") {
            if expected["library"] != library || expected["endpoint"] != endpoint {
                return Err("라이브러리 또는 서버 변경됨 · 다시 확인 필요");
            }
            if !online || endpoint.is_empty() {
                return Err("서버 연결 설정 필요");
            }
            if op != "pause" {
                if !config.enabled {
                    return Err("서버 동기화 꺼짐");
                }
                lib.ensure_cloud_send().map_err(error)?;
            }
        }
        match op {
            "load" => report = Value::Null,
            "poll" => {}
            "check" => report = check(lib)?,
            "pause" => {
                lib.set_cloud_backfill_control_state(Control::Paused)
                    .map_err(error)?;
                note = "일시 정지 요청 완료 · 진행 중인 파일은 처리 후 정지".into();
            }
            "resume" if initial == Control::Paused => {
                lib.set_cloud_backfill_control_state(Control::Running)
                    .map_err(error)?;
                note = "업로드 재개 요청 완료".into();
            }
            "retry" => {
                let retry = lib.retry_failed_cloud_backfill().map_err(error)?;
                if retry.retried > 0 && initial == Control::Idle {
                    lib.set_cloud_backfill_control_state(Control::Running)
                        .map_err(error)?;
                }
                note = format!("실패 항목 {}개 다시 등록", retry.retried);
            }
            "recover" => {
                let recovery = lib.reconcile_cloud_backfill().map_err(error)?;
                note = format!(
                    "중단 {}개 · 누락 {}개 다시 등록",
                    recovery.requeued, recovery.seeded_missing
                );
            }
            "start" if initial == Control::Idle && report.is_object() => {
                let updated = check(lib)?;
                if updated != report {
                    return Err("점검 결과 변경됨 · 다시 점검한 뒤 시작 필요");
                }
                let current = lib.cloud_sync_config().map_err(error)?;
                if !current.enabled
                    || current.api_base_url.as_deref() != Some(endpoint.as_str())
                    || lib.cloud_backfill_control_state().map_err(error)? != initial
                {
                    return Err("서버 또는 전송 상태 변경됨 · 다시 확인 필요");
                }
                lib.ensure_cloud_send().map_err(error)?;
                let result = lib.seed_cloud_backfill_queue().map_err(error)?;
                lib.set_cloud_backfill_control_state(Control::Running)
                    .map_err(error)?;
                note = format!(
                    "대기 추가 {}개 · 동기화 완료 {}개",
                    result.seeded, result.skipped_replicated
                );
                report = Value::Null;
            }
            _ => return Err("업로드 상태 변경됨 · 새로고침 필요"),
        }
        let data = lib.cloud_backfill_progress().map_err(error)?;
        Ok(
            json!({"library":library,"endpoint":endpoint,"report":report,"progress":data,"note":note}),
        )
    }
}
