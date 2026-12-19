//! Read-only compatibility with historical external judgments and suggestions.
use super::{characters::Result, Library};
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};

/// Pairs whose newest decision is one Claude made (accepted or rejected). The review lists
/// leave them out. `pairs` is a JSON array of `[target_id, source_asset_id]`.
pub(super) fn settled_pairs(c: &Connection, pairs: &str) -> Result<BTreeSet<(String, String)>> {
    Ok(c.prepare(
        "SELECT json_extract(requested.value,'$[0]'),json_extract(requested.value,'$[1]')
         FROM json_each(?1) requested
         JOIN character_decisions d ON d.sequence=(
              SELECT x.sequence FROM character_decisions x
              WHERE x.target_id=json_extract(requested.value,'$[0]')
                AND x.source_asset_id=json_extract(requested.value,'$[1]')
              ORDER BY x.sequence DESC LIMIT 1)
         WHERE d.origin='automatic' AND d.decision IN ('accepted','rejected')
           AND json_valid(d.reference_snapshot)
           AND COALESCE(json_extract(d.reference_snapshot,'$.prediction.engine'),'')='claude'",
    )?
    .query_map([pairs], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?
    .collect::<std::result::Result<_, _>>()?)
}

impl Library {
    pub fn member_recommendations(
        &self,
    ) -> Result<Vec<super::character_shadow_review::ShadowReviewItem>> {
        let rows = self.connection()?.prepare(concat!(
            "WITH pending AS (SELECT asset_id,asset_hash,target_id,'claude' AS origin FROM character_member_pending
              UNION ALL SELECT asset_id,asset_hash,target_id,'crossover' FROM (",
            include_str!("character_crossover_pending.sql"),
            ")) SELECT p.asset_id,p.asset_hash,p.target_id,a.original_name,COALESCE(a.width,0),COALESCE(a.height,0),MIN(p.origin)
             FROM pending p JOIN assets a ON a.id=p.asset_id
             GROUP BY p.target_id,p.asset_id ORDER BY p.target_id,p.asset_id"
        ))?.query_map([], |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,
            r.get::<_,String>(3)?,r.get::<_,u32>(4)?,r.get::<_,u32>(5)?,r.get::<_,String>(6)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let ids = rows
            .iter()
            .map(|r| r.2.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let targets = self
            .character_targets_unlocked(&ids)?
            .into_iter()
            .map(|t| (t.id.clone(), t))
            .collect::<BTreeMap<_, _>>();
        Ok(rows
            .into_iter()
            .filter_map(
                |(asset_id, content_hash, id, original_name, width, height, origin)| {
                    let t = targets.get(&id)?;
                    Some(super::character_shadow_review::ShadowReviewItem {
                        local_hint: None,
                        verification_box: None,
                        asset_id,
                        content_hash,
                        original_name,
                        width,
                        height,
                        target_id: id,
                        target_name: t.display_name.clone(),
                        target_fingerprint: t.fingerprint.clone(),
                        reference_asset_ids: t
                            .references
                            .iter()
                            .filter(|r| r.status == "ready")
                            .take(2)
                            .filter_map(|r| r.asset_id.clone())
                            .collect(),
                        verdict: "recommended".into(),
                        origin,
                        knn3: None,
                        native_outcome: "none".into(),
                        scored_at: String::new(),
                        folded: false,
                    })
                },
            )
            .collect())
    }
}
