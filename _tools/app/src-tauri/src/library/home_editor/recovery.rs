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
            .map_err(|_| "컬렉션 휴지통을 열 수 없어요. 계정과 서버 연결을 확인해 주세요.")?;
        serde_json::to_value(page).map_err(|_| "컬렉션 목록을 읽을 수 없어요.")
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
            .map_err(|_| "복원을 요청하지 못했어요. 목록을 다시 불러와 주세요.")
    }

    pub fn video_comparison(
        &self,
        action: &str,
        id: &str,
        selected: Vec<String>,
    ) -> Result<Value, &'static str> {
        let error = |e: video::Error| match e {
            video::Error::InvalidSelection => "정상 영상 2~100개를 선택해 주세요.",
            video::Error::Busy => "영상 분석을 진행하고 있어요.",
            video::Error::Stale | video::Error::Conflict | video::Error::NotFound => {
                "영상이나 검토 상태가 바뀌었어요. 목록을 새로고침해 주세요."
            }
            _ => "영상 분석 상태와 파일을 확인해 주세요.",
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
                    .map_err(|_| "검토 방법을 선택해 주세요.")?;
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
