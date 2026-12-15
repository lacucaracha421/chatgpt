//! Read-only Home queues. Only a requested review loads display names.
use super::{eligibility, local_root, open, CATALOG_ERROR};
use std::path::Path;

type Task = (String, String, String, String);

// Merge the two local projections by character/image pair using confirmModel's
// precedence. The independent recognition cache is not opened by the pilot.
const PAIRS: &str = "
    SELECT target_id, asset_id, max(priority) AS priority FROM (
        SELECT target_id, asset_id, CASE WHEN reason='veto' THEN 2 ELSE 0 END AS priority
        FROM character_tagger_pending
        UNION ALL
        SELECT target_id, asset_id, 1 FROM character_member_pending
    ) GROUP BY target_id, asset_id";

const UNSORTED: &str = "미분류 에셋";
const SIMILAR: &str = "유사 이미지 검토";
const CONFIRM: &str = "확인";

pub fn read(root: Option<&Path>) -> Result<Vec<Task>, String> {
    // The normal PC client gets pending captures from the server status watch.
    // Only the fixture has a sample for that row.
    let (unsorted, similar, pending, confirm) = if let Some(root) = root {
        let root = local_root(root)?;
        let (conn, _guards) = open(&root)?;
        let eligible = eligibility();
        // Check both sides of a pair. Unlike the original review command, Home
        // must never release stale reviews or expose quarantined candidates.
        let sql = format!(
            "WITH visible(id) AS NOT MATERIALIZED (
                SELECT asset.id FROM assets asset WHERE {eligible}
             )
             SELECT
                (SELECT COUNT(*) FROM assets asset WHERE NOT EXISTS (
                    SELECT 1 FROM asset_classifications c WHERE c.asset_id = asset.id
                ) AND {eligible}),
                (SELECT COUNT(*) FROM similarity_reviews r
                    JOIN visible a ON a.id = r.existing_asset_id
                    JOIN visible b ON b.id = r.candidate_asset_id
                    WHERE r.status = 'open'),
                (SELECT COUNT(*) FROM ({PAIRS}) p
                    WHERE EXISTS (SELECT 1 FROM visible v WHERE v.id = p.asset_id))"
        );
        conn.query_row(&sql, [], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                0,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|_| CATALOG_ERROR)?
    } else {
        (27, 2, 3, 34)
    };

    let mut rows = Vec::new();
    let mut add = |label: &str, count: i64, unit: &str, body: String| {
        if count > 0 {
            rows.push((label.into(), String::new(), format!("{count}{unit}"), body));
        }
    };
    add(
        UNSORTED,
        unsorted,
        "",
        format!("아직 분류하지 않은 이미지가 {unsorted}장 있어요. 기존 Lakomics 홈에서 ‘미분류 에셋’을 열고 분류할 폴더를 선택하세요."),
    );
    add(
        SIMILAR,
        similar,
        "쌍",
        format!("비슷한 이미지가 {similar}쌍 있어요. 기존 Lakomics 홈에서 ‘유사 이미지 검토’를 열어 두 이미지를 비교하고 남길 이미지를 선택하세요."),
    );
    add(
        "처리 대기",
        pending,
        "",
        format!("수집 요청 {pending}건이 처리 대기 중이에요. 기존 Lakomics의 설정 › 연결에서 서버 상태를 확인하세요."),
    );
    add(
        CONFIRM,
        confirm,
        "",
        "캐릭터 후보를 검토한 뒤 기존 Lakomics 홈의 ‘확인’에서 결정할 수 있어요.".into(),
    );
    Ok(rows)
}

pub struct Review {
    pub total: i32,
    pub heading: String,
    pub detail: String,
    pub ids: Vec<String>,
}

pub fn review(root: &Path, label: &str, index: i32) -> Result<Review, String> {
    let root = local_root(root)?;
    let (conn, _guards) = open(&root)?;
    let eligible = eligibility();
    let page = match label {
        CONFIRM => format!(
            "SELECT count(*) OVER (), t.display_name,
                CASE p.priority WHEN 2 THEN '다시 확인' WHEN 1 THEN '인식 추천' ELSE '태그 추천' END
                   || coalesce(' · ' || series.name, ''),
                p.asset_id, (SELECT r.asset_id FROM character_references r
                    JOIN visible v ON v.id=r.asset_id AND v.content_hash=r.asset_hash
                    WHERE r.target_id=t.id AND r.asset_id<>p.asset_id ORDER BY r.slot LIMIT 1)
             FROM ({PAIRS}) p JOIN character_targets t ON t.id=p.target_id
             LEFT JOIN classification_entries series ON series.id=t.series_classification_id
             WHERE EXISTS (SELECT 1 FROM visible v WHERE v.id=p.asset_id)
             ORDER BY CASE p.priority WHEN 1 THEN 0 WHEN 0 THEN 1 ELSE 2 END, t.id, p.asset_id"
        ),
        SIMILAR => "SELECT count(*) OVER (), '유사 이미지 비교', '기존 이미지 · 비교 대상',
                       a.id, b.id FROM similarity_reviews r
                    JOIN visible a ON a.id=r.existing_asset_id
                    JOIN visible b ON b.id=r.candidate_asset_id
                    WHERE r.status='open' ORDER BY r.created_at, r.id".into(),
        UNSORTED => format!(
            "SELECT count(*) OVER (), coalesce(nullif(asset.title,''),asset.original_name),
                date(asset.collected_at,'localtime') || ' · ' || asset.width || ' × ' || asset.height,
                asset.id, NULL FROM assets asset WHERE NOT EXISTS (
                    SELECT 1 FROM asset_classifications c WHERE c.asset_id=asset.id
                ) AND {eligible} ORDER BY asset.collected_at DESC, asset.id DESC"
        ),
        _ => return Err(CATALOG_ERROR.into()),
    };
    let sql = format!(
        "WITH visible(id,content_hash) AS NOT MATERIALIZED (
             SELECT asset.id, asset.content_hash FROM assets asset WHERE {eligible})
         {page} LIMIT 1 OFFSET ?1"
    );
    conn.query_row(&sql, [index], |row| {
        let mut ids = vec![row.get(3)?];
        ids.extend(row.get::<_, Option<String>>(4)?);
        Ok(Review {
            total: row.get(0)?,
            heading: row.get(1)?,
            detail: row.get(2)?,
            ids,
        })
    })
    .map_err(|_| CATALOG_ERROR.into())
}
