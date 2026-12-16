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
