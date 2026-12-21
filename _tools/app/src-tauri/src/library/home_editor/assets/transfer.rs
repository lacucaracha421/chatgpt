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
            let result = self.0.ingest_media(IngestMediaRequest {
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
            });
            summary.record(index, result);
            progress(index + 1);
        }
        summary
    }
}

use crate::library::{
    Library,
    classification::list_classifications_in,
    metadata_import::{inspect, MetadataImportPlan},
    models::{ClassificationKind, CreateClassification},
};

impl MemoEditor {
    /// Use exactly the paths and fields the user previewed. A changed manifest,
    /// newly available file or redirected path requires another inspection.
    pub fn import_metadata_folder(
        &self,
        folder: &std::path::Path,
        expected: &MetadataImportPlan,
        progress: impl Fn(usize),
    ) -> Result<(DropSummary, usize, usize), &'static str> {
        let plan = inspect(folder).map_err(|_| "폴더 다시 검사 필요")?;
        if &plan != expected || plan.items.is_empty() {
            return Err("폴더 내용 변경됨 · 다시 검사 필요");
        }
        let mut db = self.0.connection().map_err(|_| "라이브러리 열기 실패")?;
        let tx = db.transaction().map_err(|_| "라이브러리 사용 중")?;
        let mut by_name = std::collections::HashMap::new();
        for entry in list_classifications_in(&tx).map_err(|_| "분류 경로 읽기 실패")? {
            by_name
                .entry((entry.parent_id, entry.name.to_lowercase()))
                .or_insert(entry.id);
        }
        let mut ids = std::collections::HashMap::new();
        let mut created = 0;
        let mut reused = 0;
        for path in plan.classification_paths {
            let mut parent = None;
            for name in &path {
                let key = (parent.clone(), name.to_lowercase());
                if let Some(id) = by_name.get(&key) {
                    parent = Some(id.clone());
                    reused += 1;
                } else {
                    let entry = Library::create_classification_on(
                        &tx,
                        CreateClassification {
                            kind: if parent.is_none() {
                                ClassificationKind::Root
                            } else {
                                ClassificationKind::Tag
                            },
                            name: name.clone(),
                            parent_id: parent,
                        },
                    )
                    .map_err(|_| "메타데이터 분류 경로 생성 실패")?;
                    created += 1;
                    by_name.insert(key, entry.id.clone());
                    parent = Some(entry.id);
                }
            }
            ids.insert(
                path.join("\0").to_lowercase(),
                parent.ok_or("분류 경로 없음")?,
            );
        }
        tx.commit().map_err(|_| "분류 폴더 저장 실패")?;
        drop(db);
        let mut summary = DropSummary::default();
        let batch = uuid::Uuid::new_v4().to_string();
        for (index, item) in plan.items.into_iter().enumerate() {
            let id = ids
                .get(&item.classification_path.join("\0").to_lowercase())
                .ok_or("분류 경로 없음")?;
            let result = self.0.ingest_media(IngestMediaRequest {
                source_path: item.source_path,
                classification_id: Some(id.clone()),
                source_url: Some(item.source_url),
                collected_at: Some(item.collected_at),
                replace_duplicate_metadata: true,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::MetadataImport,
                import_batch_id: batch.clone(),
            });
            summary.record(index, result);
            progress(index + 1);
        }
        Ok((summary, created, reused))
    }
}

impl DropSummary {
    fn record(&mut self, index: usize, result: Result<IngestOutcome, LibraryError>) {
        match result {
            Ok(IngestOutcome::Added { .. }) => self.added += 1,
            Ok(IngestOutcome::ExactDuplicate {
                existing_asset_id, ..
            }) => {
                self.duplicates += 1;
                self.existing.push((index, existing_asset_id));
            }
            Ok(IngestOutcome::ReviewPending { .. }) => self.reviews += 1,
            Err(error) => {
                self.failed += 1;
                self.failures.push((index, failure(error)));
            }
        }
    }
}
