//! Native idle maintenance. Only the current registered series may claim an image.
//! The input stamp lives with the scan, so interrupted work needs no second queue.
use super::{
    character_autotag::{enqueue, Cause},
    character_scope,
    characters::Result,
    Library,
};
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

const CANDIDATES: &str = include_str!("character_unassigned.sql");

// Do not include label edits, sort order, Extras counts or decisions: the
// placement of one image must not invalidate all the others.
pub(super) fn profile(c: &Connection, series: &str) -> Result<String> {
    let mut statement = c.prepare_cached(
        "WITH enabled AS MATERIALIZED (
            SELECT id FROM character_targets WHERE series_classification_id=?1
            AND enabled=1 AND manual_only=0 AND role='character'
        )
        SELECT json_array(id,'target') AS entry FROM enabled
        UNION ALL SELECT json_array(target_id,'reference',asset_hash) FROM character_references WHERE target_id IN enabled
        UNION ALL SELECT json_array(target_id,'region',asset_hash,bounds_json) FROM character_reference_regions WHERE target_id IN enabled
        UNION ALL SELECT json_array(target_id,'learned',asset_hash) FROM character_learned_references WHERE target_id IN enabled
        UNION ALL SELECT json_array(target_id,'tag',tag) FROM character_target_tagger_tags WHERE target_id IN enabled
        UNION ALL SELECT json_array(target_id,'exclude',tag) FROM character_target_tagger_tag_exclusions WHERE target_id IN enabled
        ORDER BY entry")?;
    let mut hash = Sha256::new();
    hash.update(super::character_worker::BASELINE.as_bytes());
    for item in statement.query_map([series], |r| r.get::<_, String>(0))? {
        hash.update(item?.as_bytes());
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Default)]
pub(super) struct Sweep {
    remaining: VecDeque<String>,
    last: Option<Instant>,
    generation: (u64, u64),
}

impl Sweep {
    pub(super) fn advance(&mut self, lib: &Library, scoring: bool) -> Result<bool> {
        if self.remaining.is_empty() {
            let changes = &lib.character_changes;
            let generation = (
                changes.definition_revision(),
                changes.suggestion_generation(),
            );
            if self.generation == generation
                && self
                    .last
                    .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
            {
                return Ok(false);
            }
            let db = lib.connection()?;
            self.remaining = db
                .prepare("SELECT classification_id FROM character_series WHERE auto_classify=1 ORDER BY classification_id")?
                .query_map([], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            self.generation = generation;
            self.last = Some(Instant::now());
        }
        let Some(series) = self.remaining.pop_front() else {
            return Ok(false);
        };
        // S36 keeps recommendations in its own read cache. Never take this
        // lock while holding the library connection.
        let reviews = lib.shadow_review_list(false, Some(&series))?;
        let held = reviews
            .items
            .iter()
            .filter(|r| !r.folded)
            .map(|r| r.asset_id.as_str())
            .collect();
        let changed = lib.reconcile_series(&series, scoring, &held)?;
        if changed >= 32 {
            self.remaining.push_back(series);
        }
        Ok(changed > 0 || !self.remaining.is_empty())
    }
}

impl Library {
    fn reconcile_series(&self, series: &str, scoring: bool, held: &HashSet<&str>) -> Result<usize> {
        let mut c = self.connection()?;
        let tx = c.transaction()?;
        let paused: bool = tx.query_row(
            "SELECT paused OR reference_refresh_paused FROM character_autotag_control WHERE singleton=1",
            [], |r| r.get(0),
        )?;
        if paused {
            return Ok(0);
        }
        let stamp = profile(&tx, series)?;
        let rows = tx
            .prepare_cached(CANDIDATES)?
            .query_map(params![scoring, series], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, bool>(4)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut changed = 0;
        let mut filed = false;
        for (id, hash, evidence, seen, extras) in rows {
            if held.contains(id.as_str()) {
                continue;
            }
            let stale = seen.as_ref() != Some(&stamp);
            if extras && !stale {
                continue;
            }
            let Some(scope) = character_scope::resolve_character_scope(&tx, &id)? else {
                continue;
            };
            if scope.series_classification_ids.as_slice() != [series] {
                continue;
            }
            if stale {
                changed += usize::from(enqueue(&tx, &id, Cause::Reconsideration)?);
            } else if let Some(scan) = evidence {
                // Only complete analyses with no actionable candidate reach
                // the bucket. Failed predictions remain eligible for repair.
                let failed: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM character_autotag_predictions WHERE evidence_id=?1
                    AND (json_extract(result_json,'$.state') IN ('error','stale') OR json_extract(result_json,'$.error') IS NOT NULL))",
                    [&scan], |r| r.get(0),
                )?;
                if failed {
                    continue;
                }
                character_scope::set_assignment_source(
                    &tx,
                    &id,
                    character_scope::ASSIGNMENT_AUTO_UNMATCHED,
                )?;
                self.file_unmatched(&tx, series, &id, &hash)?;
                filed = true;
                changed += 1;
            }
            if changed >= 32 {
                break;
            }
        }
        tx.commit()?;
        if filed {
            self.character_changes.series_analysed([series]);
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{
        character_autotag::{Prediction, ReviewState},
        character_scan::ScanResult,
        characters::tests::Fixture,
    };
    use serde_json::json;

    #[test]
    fn automatic_history_preserves_a_manual_extras_placement() {
        let f = Fixture::new();
        let target = f.ready("A");
        let lib = &f.library;
        {
            let db = lib.connection().unwrap();
            let bucket =
                super::super::character_extras::ensure_extras_in(&db, &f.series, None).unwrap();
            db.execute("INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
                SELECT ?1,id,id,content_hash,'accepted','manual','{}','manual','now' FROM assets WHERE id='asset-5'",
                [&bucket]).unwrap();
        }
        assert_eq!(
            lib.reconcile_series(&f.series, false, &HashSet::new())
                .unwrap(),
            0
        );
        let receipt = lib
            .request_refresh_in_scope(&target.id, target.revision, true)
            .unwrap();
        assert_eq!(receipt.eligible_count, 0);
    }

    #[test]
    fn historical_unassigned_is_scanned_once_then_revisited_on_new_recognition_inputs() {
        let f = Fixture::new();
        let target = f.ready("A");
        let lib = &f.library;
        lib.character_wake
            .auto_file
            .store(true, std::sync::atomic::Ordering::Release);
        let step = |held| lib.reconcile_series(&f.series, false, &held).unwrap();
        assert_eq!(step(HashSet::from(["asset-5"])), 0);
        assert_eq!(step(HashSet::new()), 1);
        let job = lib.claim_character_autotag().unwrap().unwrap();
        assert_eq!(job.asset_id, "asset-5");
        {
            let mut db = lib.connection().unwrap();
            let tx = db.transaction().unwrap();
            let context = lib
                .character_autotag_context(&tx, &job, &"a".repeat(64))
                .unwrap();
            lib.publish_character_autotag(
                &tx,
                &job,
                &context,
                &[Prediction {
                    target_id: target.id.clone(),
                    result: ScanResult {
                        asset_id: job.asset_id.clone(),
                        content_hash: job.content_hash.clone(),
                        state: "unmatched".into(),
                        error: None,
                        evidence: Some(json!({"wholeFallback":true})),
                    },
                }],
                ReviewState::Unresolved,
                &json!([]),
            )
            .unwrap();
            tx.commit().unwrap();
        }
        assert_eq!(step(HashSet::from(["asset-5"])), 0);
        assert_eq!(step(HashSet::new()), 1);
        assert_eq!(
            lib.character_relations_for_asset("asset-5").unwrap().len(),
            1
        );
        assert_eq!(step(HashSet::new()), 0);
        lib.connection()
            .unwrap()
            .execute(
                "INSERT INTO character_target_tagger_tags(target_id,tag) VALUES(?1,'new_name')",
                [target.id],
            )
            .unwrap();
        assert_eq!(step(HashSet::new()), 1);
        assert_eq!(
            lib.character_autotag_job("asset-5")
                .unwrap()
                .unwrap()
                .generation,
            job.generation + 1
        );
    }
}
