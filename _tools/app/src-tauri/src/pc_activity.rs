//! Narrow activity API for the native host. Commands act on the live row,
//! never a group name or scan handle supplied by the UI.
pub use crate::activities::{activity_snapshot, dismiss_activity, Activity, Job, Snapshot};
use crate::library::MemoEditor;

impl MemoEditor {
    pub fn pc_activity_control(
        &self,
        id: &str,
        action: &str,
        online: bool,
    ) -> Result<(), &'static str> {
        let row = activity_snapshot()
            .jobs
            .into_iter()
            .find(|r| r.id == id)
            .ok_or("작업 상태 변경됨")?;
        let pause = action == "pause";
        let retry = action == "retry" && row.state == "failed";
        if !retry
            && (row.finished_at.is_some()
                || !row.pausable
                || !(pause || action == "resume")
                || pause == (row.state == "paused"))
        {
            return Err("작업 상태 변경됨");
        }
        match (row.kind.as_str(), row.pause_group.as_deref()) {
            (_, Some("character")) if !retry => {
                self.pc_library()
                    .set_character_incremental_paused(pause)
                    .map_err(|_| "자동 분석 설정 변경 실패")?;
                if !pause {
                    self.start_idle_organizer();
                }
            }
            ("video_similarity", Some(group)) => {
                let key = group
                    .strip_prefix("video-similarity:")
                    .filter(|s| !s.is_empty())
                    .ok_or("검사 기록 확인 필요")?;
                self.video_comparison(if pause { "cancel" } else { "resume" }, key, Vec::new())?;
            }
            ("cloud_upload", Some("cloud")) | ("cloud_upload_problem", _) if online => {
                let current = self.pc_uploads("load", &serde_json::Value::Null, true)?;
                self.pc_uploads(action, &current, true)?;
            }
            _ => return Err("작업 상태와 실행 조건 확인 필요"),
        }
        if retry {
            dismiss_activity(id.into());
        }
        Ok(())
    }

    pub fn pc_project_upload(&self) {
        let _ = self.pc_library().cloud_backfill_progress();
    }
}
