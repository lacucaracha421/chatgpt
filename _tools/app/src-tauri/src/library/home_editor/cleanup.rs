//! Asset cleanup uses desktop transactions under the native editor lease.
//! Reading a confirmation or a recommendation does not acquire a writer.
use super::MemoEditor;
use crate::library::{
    error::LibraryError,
    library_id_on,
    models::{
        AccountRole, ClueKey, ClueSide, ImageSimilarityScan, PurgeSummary, SimilarityClues,
        SimilarityDecision, SimilarityDecisionRequest, TrashPolicy,
    },
    similarity, similarity_scan, trash,
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

const READ_ERROR: &str = "목록을 불러오지 못했어요. 다시 시도해 주세요.";
const REVIEW_CHANGED: &str = "검토할 이미지가 바뀌었어요. 목록을 다시 불러와 주세요.";

// The same items can leave the trash and return between preview and submit.
// Include the trash timestamp as well as identity, across all pages.
fn token(db: &Connection, items: &[trash::TrashCandidate]) -> Result<String, LibraryError> {
    let bytes = serde_json::to_vec(&(library_id_on(db)?, items))
        .map_err(|_| LibraryError::InvalidAssetSelection)?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

impl MemoEditor {
    /// Use the read transaction that supplied the displayed count and bytes.
    pub fn trash_token(db: &Connection) -> Result<String, &'static str> {
        let items = trash::empty_candidates(db).map_err(|_| READ_ERROR)?;
        token(db, &items).map_err(|_| READ_ERROR)
    }

    pub fn empty_confirmed_trash(&self, expected: &str) -> Result<PurgeSummary, &'static str> {
        self.0
            .empty_trash_if(|db, items| {
                if token(db, items)? != expected {
                    return Err(LibraryError::InvalidAssetSelection);
                }
                Ok(())
            })
            .map_err(|err| match err {
                LibraryError::InvalidAssetSelection => {
                    "휴지통 내용이 바뀌었어요. 새로고침 후 다시 확인해 주세요."
                }
                _ => "휴지통을 비우지 못했어요. 남은 항목을 확인해 주세요.",
            })
    }

    pub fn restore_trash(&self, ids: &[String]) -> Result<(), &'static str> {
        self.manage_assets("restore", ids, "")
    }

    pub fn save_trash_retention(&self, days: Option<u32>) -> Result<(), &'static str> {
        self.0
            .set_trash_policy(TrashPolicy {
                retention_days: days,
            })
            .map_err(|err| match err {
                LibraryError::InvalidTrashRetention => {
                    "보존 기간은 1일부터 3650일까지 설정할 수 있어요."
                }
                _ => "휴지통 보존 기간을 저장하지 못했어요.",
            })
    }

    pub fn review_clues(
        db: &Connection,
        left: &str,
        right: &str,
    ) -> Result<
        (
            SimilarityClues,
            Option<ClueKey>,
            Option<ClueSide>,
            AccountRole,
            AccountRole,
        ),
        &'static str,
    > {
        let ids = [left.to_owned(), right.to_owned()];
        let summaries = similarity::load_asset_summaries(db, &ids).map_err(|_| READ_ERROR)?;
        let roles = similarity::load_account_roles(db, &ids).map_err(|_| READ_ERROR)?;
        let side = |id: &str| {
            let asset = summaries.get(id).ok_or(REVIEW_CHANGED)?;
            let role = similarity::posting_handle(asset)
                .and_then(|_| roles.get(id))
                .copied()
                .unwrap_or_default();
            Ok::<_, &'static str>((asset, role))
        };
        let (a, ar) = side(left)?;
        let (b, br) = side(right)?;
        let (clues, reason, favoured) = similarity::comparison_clues(a, ar, b, br);
        Ok((clues, reason, favoured, ar, br))
    }

    pub fn decide_similarity(&self, id: &str, decision: &str) -> Result<(), &'static str> {
        let decision = match decision {
            "keep_existing" => SimilarityDecision::KeepExisting,
            "replace_existing" => SimilarityDecision::ReplaceExisting,
            "keep_both" => SimilarityDecision::KeepBoth,
            _ => return Err("남길 이미지를 선택해 주세요."),
        };
        self.0
            .decide_similarity_review(SimilarityDecisionRequest {
                review_id: id.to_owned(),
                decision,
            })
            .map_err(|err| match err {
                LibraryError::SimilarityReviewNotFound
                | LibraryError::SimilarityReviewConflict
                | LibraryError::AssetNotFound => REVIEW_CHANGED,
                _ => "검토 결과를 저장하지 못했어요. 다시 시도해 주세요.",
            })
    }

    pub fn scan_status(db: &Connection) -> Result<Option<ImageSimilarityScan>, &'static str> {
        similarity_scan::scan_progress(db).map_err(|_| READ_ERROR)
    }

    /// An empty id starts or resumes the desktop scan. Advance one batch per call.
    pub fn scan_similarity(&self, id: &str) -> Result<ImageSimilarityScan, &'static str> {
        if id.is_empty() {
            self.0.start_image_similarity_scan()
        } else {
            self.0.run_image_similarity_scan_batch(id)
        }
        .map_err(|_| "유사 이미지 검사를 진행하지 못했어요. 다시 시도해 주세요.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;

    #[test]
    fn empty_trash_rejects_a_restored_and_retrashed_item() {
        let dir = tempfile::tempdir().unwrap();
        let editor = MemoEditor(Library::open(dir.path()).unwrap());
        let initial = {
            let db = editor.0.connection().unwrap();
            db.execute(
                "INSERT INTO assets(id,content_hash,media_kind,original_name,relative_path,
                    thumbnail_relative_path,byte_size,width,height,collected_at,status,trashed_at)
                 VALUES('a','hash-a','image','a.png','assets/a.png','thumbnails/a.webp',
                    1,1,1,?1,'trash',?1)",
                ["2026-01-01T00:00:00Z"],
            )
            .unwrap();
            MemoEditor::trash_token(&db).unwrap()
        };
        let ids = ["a".to_owned()];
        editor.restore_trash(&ids).unwrap();
        editor.manage_assets("trash", &ids, "").unwrap();
        assert!(editor.empty_confirmed_trash(&initial).is_err());
        assert_eq!(editor.0.list_trash(None, 1).unwrap().total_count, 1);
    }
}
