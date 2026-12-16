//! Native PC media actions reuse the desktop library's staging and video locks.
use super::MemoEditor;

impl MemoEditor {
    #[cfg(windows)]
    pub fn stage_drag(
        &self,
        ids: &[String],
        mask: bool,
    ) -> Result<
        (
            Vec<std::path::PathBuf>,
            std::path::PathBuf,
            impl FnOnce() + Send + 'static,
        ),
        &'static str,
    > {
        let staged = self
            .0
            .prepare_asset_drag_masked(ids, mask)
            .map_err(|_| "파일을 준비할 수 없어요. 원본과 선택한 항목을 확인해 주세요.")?;
        // A cancelled gesture drops the guard. Async targets can still read after a drop.
        Ok((staged.files.clone(), staged.preview.clone(), move || {
            staged.retain_for_external_copy()
        }))
    }

    /// A single idle turn, using the desktop reservation and stop controls.
    /// Failed videos only re-enter this queue via an explicit retry.
    pub fn prepare_idle_video(&self) -> Result<(Option<String>, bool), &'static str> {
        // Do not create a tracked maintenance run or update its timestamps
        // just because the user navigated to a fresh gallery page.
        let pending =
            self.0
                .connection()
                .ok()
                .and_then(|db| {
                    db.query_row(
            "SELECT EXISTS(SELECT 1 FROM video_assets v JOIN assets a ON a.id=v.asset_id
                           WHERE v.preparation_state='pending' AND a.status='normal')",
            [], |row| row.get::<_, bool>(0),
        ).ok()
                })
                .ok_or("영상 대기 목록을 읽지 못했어요.")?;
        if !pending || crate::workload::is_restricted() {
            return Ok((None, false));
        }
        let progress = self
            .0
            .prepare_pending_videos(1)
            .map_err(|_| "영상 준비를 시작하지 못했어요.")?;
        let more = progress.processed != 0 && progress.remaining != 0;
        Ok((progress.changed_asset_ids.into_iter().next(), more))
    }

    pub fn prepare_one_video(&self, id: &str, retry: bool) -> Result<(), &'static str> {
        if retry {
            self.0
                .retry_video_preparation(id)
                .map_err(|_| "영상 상태가 바뀌었어요. 새로고침해 주세요.")?;
        }
        self.0
            .prepare_selected_video(id)
            .map_err(|_| "미리보기 준비에 실패했어요. 원본 영상과 FFmpeg를 확인해 주세요.")
    }
}
