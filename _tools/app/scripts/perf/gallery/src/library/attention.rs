//! Read-only Home queues. No titles, paths or note content leave the catalog.
use super::{eligibility, local_root, open, CATALOG_ERROR};
use std::path::Path;

type Task = (String, String, String, String);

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
                (SELECT COUNT(*) FROM character_tagger_pending p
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
        "미분류 에셋",
        unsorted,
        "",
        format!("아직 분류하지 않은 이미지가 {unsorted}장 있어요. 기존 Lakomics 홈에서 ‘미분류 에셋’을 열고 분류할 폴더를 선택하세요."),
    );
    add(
        "유사 이미지 검토",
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
        "확인",
        confirm,
        "",
        format!("캐릭터 태그 후보 {confirm}건이 있어요. 기존 Lakomics 홈에서 ‘확인’을 열어 캐릭터가 맞는지 검토하세요."),
    );
    Ok(rows)
}
