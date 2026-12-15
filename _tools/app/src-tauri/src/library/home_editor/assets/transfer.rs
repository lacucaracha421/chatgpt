//! One explicit drop is one import batch. The desktop ingestion path handles
//! format checks, deduplication, folder links and similarity review.
use super::MemoEditor;
use crate::library::models::{ImportSource, IngestMediaRequest, IngestOutcome};
use std::path::PathBuf;

#[derive(Default)]
pub struct DropSummary {
    pub added: usize,
    pub duplicates: usize,
    pub reviews: usize,
    pub failed: usize,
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
                Ok(IngestOutcome::ExactDuplicate { .. }) => summary.duplicates += 1,
                Ok(IngestOutcome::ReviewPending { .. }) => summary.reviews += 1,
                Err(_) => summary.failed += 1,
            }
            progress(index + 1);
        }
        summary
    }
}
