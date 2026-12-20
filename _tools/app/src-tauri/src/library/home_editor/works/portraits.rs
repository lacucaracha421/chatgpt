//! Use the character gallery for linked choices and dedicated imports for manual favorites.
use super::{MemoEditor, Reply};
use crate::library::{
    character_hub::{BrowseQuery, BrowseView},
    models::{ImportSource, IngestMediaRequest, IngestOutcome, MediaKindFilter, MediaSummary},
};
use serde_json::{json, Value};
use std::{io::Write, path::Path};

const LIMIT: u64 = 64 * 1024 * 1024;

impl MemoEditor {
    pub(super) fn pc_favorite_files(&self, v: Value) -> Reply {
        let query = BrowseQuery {
            series_id: v["series"].as_str().ok_or("시리즈 확인 필요")?.to_owned(),
            target_id: Some(v["target"].as_str().ok_or("캐릭터 확인 필요")?.to_owned()),
            after: v["after"].as_str().map(str::to_owned),
            group_id: None,
            reference_target_id: None,
            limit: 24,
            all: false,
            series_filter: None,
        };
        let view = BrowseView {
            media_kind: Some(MediaKindFilter::Images),
            ..Default::default()
        };
        let page = self
            .0
            .browse_character_assets_with_view(query, &view)
            .map_err(|_| "연결된 이미지 확인 실패")?;
        let ids = page
            .items
            .into_iter()
            .filter(|a| matches!(a.media, MediaSummary::Image))
            .map(|a| a.id)
            .collect::<Vec<_>>();
        Ok(json!({"images":ids,"next":page.next_cursor}))
    }

    pub fn pc_import_portrait(&self, path: &Path) -> Reply {
        let ext = path
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "jfif" | "webp") {
            return Err("JPG, PNG, WebP 이미지 선택 필요");
        }
        let info = std::fs::symlink_metadata(path).map_err(|_| "이미지 열기 실패")?;
        if !info.is_file() || !(1..=LIMIT).contains(&info.len()) {
            return Err("이미지 파일 확인 필요 · 최대 64MB");
        }
        let outcome = self
            .0
            .ingest_media(IngestMediaRequest {
                source_path: path.to_owned(),
                classification_id: None,
                source_url: None,
                collected_at: None,
                replace_duplicate_metadata: false,
                source_published_at: None,
                creator_name: None,
                creator_handle: None,
                creator_url: None,
                import_source: ImportSource::FavoriteCover,
                import_batch_id: uuid::Uuid::new_v4().to_string(),
            })
            .map_err(|_| "대표 이미지 가져오기 실패")?;
        match outcome {
            IngestOutcome::Added { asset } if matches!(asset.media, MediaSummary::Image) => {
                Ok(json!(asset.id))
            }
            IngestOutcome::ExactDuplicate {
                existing_asset_id, ..
            } => Ok(json!(existing_asset_id)),
            IngestOutcome::ReviewPending { .. } => Err("비슷한 이미지 검토 후 다시 선택하십시오."),
            _ => Err("정지 이미지 선택 필요"),
        }
    }

    pub fn pc_paste_portrait(&self, png: &[u8]) -> Reply {
        if !(1..=LIMIT).contains(&(png.len() as u64)) || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("클립보드 이미지 확인 필요 · 최대 64MB");
        }
        let mut temp = tempfile::Builder::new()
            .prefix("favorite-")
            .suffix(".png")
            .tempfile()
            .map_err(|_| "붙여넣기 준비 실패")?;
        temp.write_all(png).map_err(|_| "붙여넣기 준비 실패")?;
        let path = temp.into_temp_path();
        let result = self.pc_import_portrait(path.as_ref());
        path.close().map_err(|_| "붙여넣기 임시 파일 정리 실패")?;
        result
    }
}
