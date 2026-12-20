//! Cross-work Kakao reviews use the same pending bindings, ranges and
//! dismissal commands as a single collection.
use super::{failure, MemoEditor, Reply};
use crate::library::{
    collection_volume_range::CollectionVolumeRange,
    kakao_review::{self, KakaoReview},
};
use serde_json::{json, Value};

fn gaps(review: &KakaoReview) -> Vec<(i64, i64)> {
    let bounds = CollectionVolumeRange {
        min_volume: review.min_volume,
        max_volume: review.max_volume,
        restart_numbering: review.restart_numbering,
        hide_connection_prompt: review.hide_connection_prompt,
    };
    let (low, high) = bounds.mapped_bounds();
    let observed = review
        .highest_owned_volume
        .max(review.volumes.last().copied().unwrap_or(0));
    let end = if bounds.restart_numbering {
        high.unwrap_or(review.highest_owned_volume)
    } else {
        high.unwrap_or(observed).min(observed)
    };
    let mut from = low.unwrap_or(1).max(1);
    let mut ranges = Vec::new();
    // Work with intervals so sparse series do not expand into thousands of rows.
    for &n in &review.volumes {
        if n > end {
            break;
        }
        if n < from {
            continue;
        }
        if n > from {
            ranges.push((from, n - 1));
        }
        from = n + 1;
    }
    if from <= end {
        ranges.push((from, end));
    }
    ranges
}

impl MemoEditor {
    pub(super) fn pc_kakao_review(&self, op: &str, id: &str, input: Value) -> Reply {
        let db = &self.0;
        if op == "review-change" {
            let selected = {
                let conn = db.connection().map_err(failure)?;
                kakao_review::load(&conn, id).map_err(failure)?
            };
            if json!(selected) != input["review"] {
                return Err("연결 정보가 변경되었습니다. 목록을 새로 확인하십시오.");
            }
            let exclude = input["exclude"].as_bool().ok_or("점검 상태 확인 필요")?;
            if selected.bound {
                db.set_kakao_partial_dismissed(id, exclude)
                    .map_err(failure)?;
            } else {
                db.set_collection_volume_range(
                    id,
                    selected.min_volume,
                    selected.max_volume,
                    exclude,
                    selected.restart_numbering,
                )
                .map_err(failure)?;
            }
        }
        let conn = db.connection().map_err(failure)?;
        let titles = conn
            .prepare("SELECT id,name FROM collections WHERE type='manga' ORDER BY name,id")
            .and_then(|mut stmt| {
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|_| "작품 목록 읽기 실패")?;
        let mut result = Vec::new();
        for (id, name) in titles {
            let review = kakao_review::load(&conn, &id).map_err(failure)?;
            let missing = if review.bound { gaps(&review) } else { vec![] };
            let category = if !review.bound {
                if review.hide_connection_prompt {
                    "excluded"
                } else {
                    "unlinked"
                }
            } else if missing.is_empty() {
                continue;
            } else if review.partial_dismissed {
                "excluded"
            } else {
                "partial"
            };
            result.push(json!({"name":name,"review":review,"missing":missing,"category":category}));
        }
        Ok(Value::Array(result))
    }
}
