//! Keep the authority checks and video lifecycle in the existing desktop library.
use super::MemoEditor;
use crate::library::video_similarity::{self as video, VideoDecisionRequest, VideoScanRequest};
use serde_json::{json, Value};

impl MemoEditor {
    pub fn trashed_works(&self) -> Result<Value, &'static str> {
        #[cfg(windows)]
        let config = std::env::var_os("APPDATA").map(std::path::PathBuf::from);
        #[cfg(not(windows))]
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config")));
        if let Some(path) = config
            .map(|p| p.join("com.lakomics.desktop/library-machine.json"))
            .filter(|p| p.is_absolute() && p.is_file())
        {
            self.0.use_machine_settings(path);
        }
        let page = self
            .0
            .list_collection_trash()
            .map_err(|_| "컬렉션 휴지통 열기 실패 · 계정과 서버 연결 확인 필요")?;
        serde_json::to_value(page).map_err(|_| "컬렉션 목록 불러오기 실패")
    }

    pub fn trashed_cover(&self, work: &str) -> Option<Vec<u8>> {
        self.0.collection_trash_cover(work).ok().flatten()
    }

    pub fn queue_restore_work(
        &self,
        work: &str,
        revision: i64,
        library: &str,
        epoch: i64,
    ) -> Result<(), &'static str> {
        self.0
            .restore_collection_work(work, revision, library, epoch)
            .map_err(|_| "복원 요청 실패 · 목록 새로고침 필요")
    }

    pub fn video_comparison(
        &self,
        action: &str,
        id: &str,
        selected: Vec<String>,
    ) -> Result<Value, &'static str> {
        let error = |e: video::Error| match e {
            video::Error::InvalidSelection => "정상 영상 2~100개를 선택하십시오.",
            video::Error::Busy => "영상 분석 중",
            video::Error::Stale | video::Error::Conflict | video::Error::NotFound => {
                "영상 또는 검토 상태 변경됨 · 목록 새로고침 필요"
            }
            _ => "영상 분석 상태와 파일을 확인하십시오.",
        };
        let scan = match action {
            "load" => self.0.latest_video_similarity_scan().map_err(error)?,
            "start" => Some(
                self.0
                    .start_video_similarity_scan(VideoScanRequest {
                        asset_ids: selected,
                    })
                    .map_err(error)?,
            ),
            "cancel" => Some(self.0.cancel_video_similarity_scan(id).map_err(error)?),
            "resume" => Some(self.0.resume_video_similarity_scan(id).map_err(error)?),
            _ => {
                let decision = serde_json::from_value(json!(action))
                    .map_err(|_| "검토 방법 선택 필요")?;
                self.0
                    .decide_video_similarity_review(VideoDecisionRequest {
                        review_id: id.into(),
                        decision,
                    })
                    .map_err(error)?;
                self.0.latest_video_similarity_scan().map_err(error)?
            }
        };
        let page = self
            .0
            .list_video_similarity_reviews(None, 1)
            .map_err(error)?;
        Ok(
            json!({"scan":scan,"count":page.total_count,"pair":page.items.first().map(|pair|json!({
                "id":pair.id,"left":pair.left.id,"right":pair.right.id,"evidence":pair.evidence
            }))}),
        )
    }
}
