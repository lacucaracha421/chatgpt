//! Use the desktop artist exclusions and viewing history.
use super::MemoEditor;
use std::collections::{HashMap, HashSet};

const READ: &str = "작가 제외 폴더를 불러오지 못했어요.";
const WRITE: &str = "작가 제외 폴더를 저장하지 못했어요.";

pub struct ArtistFolder {
    pub id: String,
    pub path: String,
    pub count: u64,
    pub excluded: bool,
    pub inherited: bool,
}

impl MemoEditor {
    pub fn artist_folders(&self) -> Result<Vec<ArtistFolder>, &'static str> {
        let folders = self.0.list_classifications().map_err(|_| READ)?;
        let index: HashMap<_, _> = folders.iter().map(|f| (&f.id, f)).collect();
        let excluded: HashMap<_, _> = self
            .0
            .list_artist_excluded_folders()
            .map_err(|_| READ)?
            .into_iter()
            .map(|f| (f.id, f.image_count))
            .collect();
        let mut rows = Vec::with_capacity(folders.len());
        for folder in &folders {
            let mut parts = Vec::new();
            let mut seen = HashSet::new();
            let mut cursor = Some(folder);
            let mut inherited = false;
            while let Some(f) = cursor {
                if !seen.insert(&f.id) {
                    break;
                }
                if f.id != folder.id && excluded.contains_key(&f.id) {
                    inherited = true;
                }
                parts.push(f.name.as_str());
                cursor = f.parent_id.as_ref().and_then(|id| index.get(id).copied());
            }
            parts.reverse();
            rows.push(ArtistFolder {
                id: folder.id.clone(),
                path: parts.join(" › "),
                count: excluded
                    .get(&folder.id)
                    .copied()
                    .or(folder.total_asset_count)
                    .unwrap_or(folder.asset_count),
                excluded: excluded.contains_key(&folder.id),
                inherited,
            });
        }
        rows.sort_by_key(|r| !r.excluded);
        Ok(rows)
    }

    pub fn set_artist_folder_excluded(&self, id: &str, excluded: bool) -> Result<(), &'static str> {
        // Preserve other exclusions even if the dialog was left open for a while.
        let mut ids: Vec<_> = self
            .0
            .list_artist_excluded_folders()
            .map_err(|_| READ)?
            .into_iter()
            .map(|row| row.id)
            .collect();
        if ids.iter().any(|v| v == id) == excluded {
            return Ok(());
        }
        if excluded {
            ids.push(id.to_owned());
        } else {
            ids.retain(|v| v != id);
        }
        self.0.set_artist_excluded_folders(&ids).map_err(|_| WRITE)
    }

    pub fn record_rediscovery_opened(&self, id: &str) -> Result<(), &'static str> {
        self.0
            .record_asset_opened(id, &chrono::Utc::now().to_rfc3339())
            .map_err(|_| "감상 기록을 저장하지 못했어요.")
    }
}
