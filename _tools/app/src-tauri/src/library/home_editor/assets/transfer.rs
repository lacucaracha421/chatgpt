//! One explicit drop is one import batch. The desktop ingestion path handles
//! format checks, deduplication, folder links and similarity review.
use super::MemoEditor;
use crate::library::error::LibraryError;
use crate::library::models::{ImportSource, IngestMediaRequest, IngestOutcome};
use std::path::PathBuf;

#[derive(Default)]
pub struct DropSummary {
    pub added: usize,
    pub duplicates: usize,
    pub reviews: usize,
    pub failed: usize,
    /// Input indices let the caller retain its own validated source paths for retries.
    pub failures: Vec<(usize, &'static str)>,
    pub existing: Vec<(usize, String)>,
}

fn failure(error: LibraryError) -> &'static str {
    match error {
        LibraryError::ReadSource { .. } | LibraryError::MediaNotFound => "원본 파일 읽기 실패",
        LibraryError::UnsupportedImage => "지원하지 않는 이미지 형식 또는 파일 손상",
        LibraryError::UnsupportedVideo => "지원하지 않는 영상 형식 또는 파일 손상",
        LibraryError::VideoToolUnavailable => "영상 처리 도구 실행 실패",
        LibraryError::VideoPreparationFailed => "영상 미리보기 준비 실패",
        LibraryError::DuplicateInTrash => "휴지통에 같은 파일 있음 · 복원 필요",
        LibraryError::DuplicateOriginalCorrupt => "라이브러리에 있는 원본 손상",
        LibraryError::ClassificationNotFound => "대상 폴더 없음",
        LibraryError::WriteAsset { .. } => "라이브러리에 파일 쓰기 실패",
        LibraryError::UnsafeMediaPath => "사용할 수 없는 미디어 경로",
        _ => "라이브러리 등록 실패",
    }
}

impl MemoEditor {
    pub fn import_dropped(
        &self,
        files: Vec<PathBuf>,
        classification_id: Option<String>,
        progress: impl Fn(usize),
    ) -> DropSummary {
        let mut summary = DropSummary::default();
        let batch = uuid::Uuid::new_v4().to_string();
        for (index, source_path) in files.into_iter().enumerate() {
            match self.0.ingest_media(IngestMediaRequest {
                source_path,
                classification_id: classification_id.clone(),
                source_url: None,
                collected_at: None,
                replace_duplicate_metadata: false,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::Direct,
                import_batch_id: batch.clone(),
            }) {
                Ok(IngestOutcome::Added { .. }) => summary.added += 1,
                Ok(IngestOutcome::ExactDuplicate {
                    existing_asset_id, ..
                }) => {
                    summary.duplicates += 1;
                    summary.existing.push((index, existing_asset_id));
                }
                Ok(IngestOutcome::ReviewPending { .. }) => summary.reviews += 1,
                Err(error) => {
                    summary.failed += 1;
                    summary.failures.push((index, failure(error)));
                }
            }
            progress(index + 1);
        }
        summary
    }
}
