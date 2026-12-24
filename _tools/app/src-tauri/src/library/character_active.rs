//! First-import agreement between linked PixAI names and detected people.
//! The same transaction handles either order of the two independent workers.
use super::{
    character_autotag, character_scan, character_scope as scope,
    characters::{Error, Result},
    Library,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

// A second, asynchronous writer must not settle a collision by picking its
// first winner, or silently add a second identity to an already matched crop.
pub(super) fn managed(c: &Connection, asset: &str) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_autotag_jobs j
         JOIN character_autotag_evidence e ON e.asset_id=j.asset_id AND e.generation=j.generation
            AND e.source_generation=j.source_generation AND e.content_hash=j.content_hash
         WHERE j.asset_id=?1 AND j.state='completed' AND e.id GLOB 'autotag:active:*'
           AND (EXISTS(SELECT 1 FROM asset_routing_state WHERE asset_id=?1 AND assignment_source='auto_work_tag')
             OR EXISTS(SELECT 1 FROM character_tagger_candidates WHERE asset_id=?1 AND asset_hash=j.content_hash)))",
        [asset], |r| r.get(0),
    )
}

struct Candidate {
    id: String,
    series: String,
    score: f64,
    prediction: Option<Value>,
    region: Option<[f64; 4]>,
}

fn person(result: &Value) -> Option<[f64; 4]> {
    let e = &result["evidence"];
    if result["state"] != "recommended" || e["passed"] != true || e["wholeFallback"] != false {
        return None;
    }
    let index = usize::try_from(e["bestQueryCrop"].as_u64()?).ok()?;
    character_scan::box_region(e["queryBoxes"].as_array()?.get(index)?)
}

// A work tag can identify a destination without inventing a character.
// Require three distinct reference images and no competing series, even
// outside this category. Multiple tags must converge on the same destination.
fn work_from_references(c: &Connection, asset: &str, scan: &str) -> Result<Option<String>> {
    Ok(c.query_row(
        "WITH works AS (
           SELECT q.tag, MIN(t.series_classification_id) AS series
           FROM asset_auto_tags q
           JOIN auto_tag_vocabulary v ON v.tag=q.tag AND v.category='copyright'
           JOIN asset_auto_tags example ON example.tag=q.tag AND example.score>=?3
           JOIN character_references r ON r.asset_id=example.asset_id
           JOIN assets a ON a.id=r.asset_id AND a.content_hash=r.asset_hash AND a.status='normal'
           JOIN character_targets t ON t.id=r.target_id AND t.role='character' AND t.enabled=1
           WHERE q.asset_id=?1 AND q.score>=?3 AND t.series_classification_id IS NOT NULL
             AND NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits x
               WHERE x.asset_id IN (q.asset_id,example.asset_id) AND x.tag=q.tag AND x.state='removed')
           GROUP BY q.tag HAVING COUNT(DISTINCT t.series_classification_id)=1
             AND COUNT(DISTINCT example.asset_id)>=3
         )
         SELECT MIN(series) FROM works HAVING COUNT(DISTINCT series)=1
           AND MIN(series) IN (SELECT value FROM character_autotag_evidence e,
             json_each(e.scope_json,'$.registeredSeriesIds') WHERE e.id=?2)",
        params![asset,scan,super::auto_tags::CHARACTER_MIN_SCORE], |r| r.get(0),
    ).optional()?)
}

impl Library {
    pub(super) fn apply_active_import(&self, c: &Connection, asset: &str) -> Result<bool> {
        let scan: Option<String> = c.query_row(
            "SELECT e.id FROM character_autotag_jobs j
             JOIN assets a ON a.id=j.asset_id AND a.content_hash=j.content_hash
                AND a.relative_path=j.relative_path AND a.status='normal' AND a.media_kind='image'
             JOIN character_autotag_evidence e ON e.asset_id=a.id AND e.content_hash=a.content_hash
                AND e.generation=j.generation AND e.source_generation=j.source_generation
             WHERE j.asset_id=?1 AND j.state='completed' AND j.cause='ingestion' AND j.generation=1
                AND e.id GLOB 'autotag:active:*'
                AND (EXISTS(SELECT 1 FROM asset_tagger_character_scores s
                    WHERE s.asset_id=a.id AND s.source='pixai' AND s.score>=?2)
                  OR EXISTS(SELECT 1 FROM asset_auto_tags q JOIN auto_tag_vocabulary v USING(tag)
                    WHERE q.asset_id=a.id AND v.category='copyright' AND q.score>=?2))
                AND NOT EXISTS(SELECT 1 FROM character_review_completions WHERE asset_id=a.id AND generation=j.generation)
                AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id)
                AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=a.id)
                AND NOT EXISTS(SELECT 1 FROM character_decisions d JOIN character_targets t ON t.id=d.target_id
                    WHERE d.source_asset_id=a.id AND t.role='character' AND d.decision<>'rejected')
                AND NOT EXISTS(SELECT 1 FROM character_tagger_candidates WHERE asset_id=a.id AND reason='veto')",
            params![asset, super::auto_tags::CHARACTER_MIN_SCORE], |r| r.get(0),
        ).optional()?;
        let Some(scan) = scan else { return Ok(false) };
        let job = character_autotag::read_job(c, asset)?.ok_or(Error::Stale)?;
        let [folder] = job.classification_ids.as_slice() else {
            return Ok(false);
        };
        if scope::placement_protected(c, asset, folder)? {
            return Ok(false);
        }
        let Some(mut allowed) = scope::resolve_character_scope(c, asset)? else {
            return Ok(false);
        };
        // Late PixAI can arrive after normal unmatched routing. Reopen only
        // the exact automatic fallback of this scan, never a manual placement.
        let fallback: Option<(String, String)> = c
            .query_row(
                "SELECT r.initial_classification_id,t.id FROM asset_routing_state r
             JOIN character_autotag_evidence e ON e.id=?2
             JOIN character_relations m ON m.asset_id=r.asset_id
             JOIN character_targets t ON t.id=m.target_id AND t.role='extras'
             WHERE r.asset_id=?1 AND r.assignment_source='auto_unmatched'
               AND r.initial_classification_id=json_extract(e.scope_json,'$.classificationIds[0]')
               AND t.series_classification_id=?3 AND r.initial_classification_id<>?3",
                params![asset, scan, folder],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((source, _)) = &fallback {
            if !scope::broad_folder_scope_enabled(c)?
                || scope::broad_folder_fallback_in(c, source)?.as_ref() != Some(folder)
            {
                return Ok(false);
            }
            let Some(original) = scope::resolve_from_folder(c, asset, source, true)? else {
                return Ok(false);
            };
            allowed = original;
        }
        let mut query = c.prepare(
            "SELECT t.id,t.series_classification_id,MAX(s.score),p.target_fingerprint,p.result_json
             FROM asset_tagger_character_scores s
             JOIN character_target_tagger_tags m ON m.tag=s.tag
             JOIN character_targets t ON t.id=m.target_id AND t.enabled=1 AND t.manual_only=0 AND t.role='character'
             JOIN character_autotag_evidence e ON e.id=?3
             JOIN asset_classifications ac ON ac.asset_id=s.asset_id AND ac.classification_id=?4
             LEFT JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.target_id=t.id
                AND p.series_id=t.series_classification_id
             WHERE s.asset_id=?1 AND s.source='pixai' AND s.score>=?2
             AND t.series_classification_id IN (SELECT value FROM json_each(e.scope_json,'$.registeredSeriesIds'))
             AND NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits x WHERE x.asset_id=s.asset_id AND x.tag=s.tag AND x.state='removed')
             AND NOT EXISTS(SELECT 1 FROM character_decisions x WHERE x.source_asset_id=s.asset_id AND x.target_id=t.id AND x.decision='rejected')
             AND NOT EXISTS(SELECT 1 FROM character_target_tagger_tag_exclusions x WHERE x.target_id=t.id AND x.tag=s.tag)
             GROUP BY t.id")?;
        let mut rows = query.query(params![
            asset,
            super::auto_tags::CHARACTER_MIN_SCORE,
            scan,
            folder
        ])?;
        let mut candidates = Vec::new();
        while let Some(row) = rows.next()? {
            let series = row.get::<_, String>(1)?;
            if !allowed.series_classification_ids.contains(&series) {
                continue;
            }
            let id = row.get::<_, String>(0)?;
            let prediction = if let Some(raw) = row.get::<_, Option<String>>(4)? {
                let target = self.read_character_target(c, &id)?;
                if !target.ready || target.fingerprint != row.get::<_, String>(3)? {
                    return Ok(false);
                }
                let result: Value = serde_json::from_str(&raw)?;
                if !matches!(result["state"].as_str(), Some("recommended" | "unmatched"))
                    || !result["error"].is_null()
                {
                    return Ok(false);
                }
                Some(result)
            } else {
                // A linked name with too few references can identify a series only.
                None
            };
            candidates.push(Candidate {
                id,
                series,
                score: row.get(2)?,
                region: prediction.as_ref().and_then(person),
                prediction,
            });
        }
        drop(rows);
        drop(query);
        let series = match candidates.first() {
            Some(first) => first.series.clone(),
            None => {
                let Some(work) = work_from_references(c, asset, &scan)? else {
                    return Ok(false);
                };
                if !allowed.series_classification_ids.contains(&work) {
                    return Ok(false);
                }
                work
            }
        };
        if scope::nearest_registered_series(c, folder)?.is_none()
            && scope::series_dismissed(c, asset, &series)?
        {
            return Ok(false);
        }
        let mixed = candidates.iter().any(|p| p.series != series);
        let mut accepted = 0;
        let mut pending = false;
        if let Some((_, extras)) = &fallback {
            if !mixed && series != *folder {
                c.execute("INSERT INTO character_decisions
                    (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
                    VALUES(?1,?2,?2,?3,'cleared','auto-work-tag',?4,'automatic',?5)",
                    params![extras,asset,job.content_hash,json!({"reason":"late_work_tag"}).to_string(),
                        chrono::Utc::now().to_rfc3339()])?;
            }
        }
        for p in &candidates {
            let collision = p.region.is_some_and(|region| {
                candidates.iter().any(|q| {
                    q.id != p.id
                        && q.region
                            .is_some_and(|other| character_scan::same_person(&region, &other))
                })
            });
            if mixed || collision {
                pending = true;
                c.execute(
                    "INSERT OR IGNORE INTO character_tagger_candidates
                     (target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
                     VALUES(?1,?2,?3,'recommendation',?4,0,?5)",
                    params![
                        p.id,
                        asset,
                        job.content_hash,
                        p.score,
                        chrono::Utc::now().to_rfc3339()
                    ],
                )?;
            } else if let Some(result) = p.prediction.as_ref().filter(|_| p.region.is_some()) {
                let target = self.read_character_target(c, &p.id)?;
                let mut evidence = result["evidence"].clone();
                evidence["taggerAgreement"] = json!(true);
                evidence["pixaiScore"] = json!(p.score);
                let snapshot = json!({"scanId":scan,"runtimeFingerprint":evidence["runtimeFingerprint"],
                    "prediction":evidence,"references":target.usable_references().collect::<Vec<_>>()});
                self.accept_s36_in(c, &target, asset, &job.content_hash, &snapshot)?;
                accepted += 1;
            } else {
                // A name alone is not a review question.
                c.execute(
                    "DELETE FROM character_tagger_candidates WHERE asset_id=?1 AND target_id=?2
                    AND asset_hash=?3 AND reason='recommendation'",
                    params![asset, p.id, job.content_hash],
                )?;
            }
        }
        if pending {
            self.character_changes
                .series_analysed(candidates.iter().map(|p| p.series.as_str()));
        }
        if mixed {
            return Ok(true);
        }
        let series = &series;
        if scope::nearest_registered_series(c, folder)?.is_none()
            || (fallback.is_some() && folder != series)
        {
            if !Self::auto_move_asset_classification_in(c, asset, folder, series)? {
                return Err(Error::Stale);
            }
            c.execute(
                "UPDATE character_autotag_jobs SET classification_ids=?2 WHERE asset_id=?1",
                params![asset, serde_json::to_string(&[series])?],
            )?;
            scope::record_auto_move(c, asset, folder, scope::ASSIGNMENT_AUTO_WORK_TAG)?;
        } else {
            scope::set_assignment_source(c, asset, scope::ASSIGNMENT_AUTO_WORK_TAG)?;
        }
        if accepted == 0 && !pending {
            let extras = super::character_extras::ensure_extras_in(c, series, None)?;
            c.execute("INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
                SELECT ?1,?2,?2,?3,'accepted','auto-work-tag',?4,'automatic',?5
                WHERE NOT EXISTS(SELECT 1 FROM character_relations WHERE asset_id=?2)",
                params![extras,asset,job.content_hash,json!({"reason":"auto_work_tag","scanId":scan}).to_string(),
                    chrono::Utc::now().to_rfc3339()])?;
        }
        c.execute(
            "UPDATE character_autotag_control SET confirmed=confirmed+?1 WHERE singleton=1",
            [accepted],
        )?;
        self.character_changes.series_analysed([series.as_str()]);
        Ok(true)
    }
}
