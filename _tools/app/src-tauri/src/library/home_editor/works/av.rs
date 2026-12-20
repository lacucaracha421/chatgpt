//! Use the same local/server route, collection writer and inbox acknowledgements as Tauri.
mod genres;

use super::{MemoEditor, Reply};
use crate::library::av_models::AvError;
use serde_json::{json, Value};

fn message(e: AvError) -> &'static str {
    match e {
        AvError::Invalid => "품번과 선택 항목 확인 필요",
        AvError::Stale => "작품 정보 변경됨 · 다시 확인 필요",
        AvError::Image => "재킷 이미지 확인 실패",
        AvError::Library(err) => super::failure(err),
        AvError::Inbox(_, _) => "수신함 상태와 서버 연결 확인 필요",
        _ => "받은 품번 처리 실패",
    }
}

impl MemoEditor {
    // The shared scheduler checks its due time before starting network work.
    // Keep even that database lookup off the Slint thread.
    pub fn pc_poll_av_inbox(&self, inactive: bool) {
        static AV_CLOCK: crate::cloud::auto_publication::Worker =
            crate::cloud::auto_publication::Worker::new();
        let library = self.0.clone();
        let restricted = crate::workload::is_restricted() || inactive;
        let _ = AV_CLOCK.submit("pc-av-schedule", move || {
            crate::library::av_link::tick(library, restricted)
        });
    }

    /// Use the same validated local paths and routed image keys as the Tauri preview.
    pub fn pc_av_jacket(
        &self,
        id: &str,
        choice: Option<&str>,
        spine: bool,
    ) -> Result<Vec<u8>, &'static str> {
        use crate::library::av_link::routed::Route;
        let db = &self.0;
        let (bytes, _) = if let Some(key) = choice {
            if db.av_link_route().map_err(message)? != Route::Server {
                return Err("재킷 후보 확인 필요");
            }
            db.routed_image(
                &db.av_inbox_session().map_err(message)?,
                id,
                spine,
                Some(key),
            )
        } else if spine {
            db.av_link_spine_source(id)
        } else {
            db.av_link_jacket(id)
        }
        .map_err(message)?;
        Ok(bytes)
    }

    pub fn pc_av_cover_thumb(&self, id: &str) -> Option<Vec<u8>> {
        use std::io::Read;
        let media = self.0.resolve_work_artwork_thumbnail(id).ok()?;
        if media.length > 8 * 1024 * 1024 {
            return None;
        }
        let mut bytes = Vec::new();
        media
            .file
            .take(8 * 1024 * 1024)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    }

    pub(super) fn pc_av_inbox(&self, op: &str, v: Value) -> Reply {
        let db = &self.0;
        if op == "av-works" {
            let con = db.connection().map_err(super::failure)?;
            let error = |_| "AV 작품 목록 읽기 실패";
            let mut query = con
                .prepare(
                    "SELECT c.id,c.name,d.product_code FROM collections c
                LEFT JOIN collection_av_details d ON d.collection_id=c.id
                WHERE c.type='av' ORDER BY c.name,c.id",
                )
                .map_err(error)?;
            let rows = query
                .query_map([], |r| {
                    Ok(json!({
                        "id":r.get::<_, String>(0)?, "name":r.get::<_, String>(1)?,
                        "productCode":r.get::<_, Option<String>>(2)?
                    }))
                })
                .map_err(error)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?;
            return Ok(Value::Array(rows));
        }
        if op == "av-people" {
            return Ok(json!(db
                .search_av_people(v.as_str().unwrap_or_default())
                .map_err(message)?));
        }
        if op == "av-apply" {
            let id = v["id"].as_str().ok_or("품번 선택 필요")?;
            let request =
                serde_json::from_value(v["request"].clone()).map_err(|_| "선택 항목 확인 필요")?;
            return Ok(json!(db.apply_av_link(id, request).map_err(message)?));
        }
        if matches!(op, "av-candidate" | "av-target") {
            let id = v["id"].as_str().ok_or("품번 선택 필요")?;
            let candidate = db
                .get_av_link_candidate(id, v["work"].as_str())
                .map_err(message)?;
            let mut view = json!(candidate);
            view["visibleGenres"] =
                genres::display(candidate.fields.genres.as_deref().unwrap_or_default());
            return Ok(view);
        }
        if op == "av-change" {
            let id = v["item"]["id"].as_str().ok_or("품번 선택 필요")?;
            let current = db
                .list_av_link_inbox()
                .map_err(message)?
                .into_iter()
                .find(|r| r.id == id)
                .ok_or("수신함 변경됨 · 새로고침 필요")?;
            if json!(current) != v["item"]
                || matches!(current.apply_state.as_deref(), Some("blocked" | "applying"))
            {
                return Err("수신함 변경됨 · 새로고침 필요");
            }
            match v["action"].as_str() {
                Some("dismiss") => db.dismiss_av_link(id),
                Some("retry") if matches!(current.status.as_str(), "error" | "not_found") => {
                    db.retry_av_link(id)
                }
                Some("fix") if matches!(current.status.as_str(), "error" | "not_found") => {
                    db.fix_av_link_code(id, v["code"].as_str().ok_or("품번 입력 필요")?)
                }
                _ => return Err("수신 상태 확인 필요"),
            }
            .map_err(message)?;
        }
        Ok(json!(db.list_av_link_inbox().map_err(message)?))
    }
}
