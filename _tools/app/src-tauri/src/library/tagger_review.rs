//! PixAI can recommend an undecided pair. Only the separate agreement policy may
//! place it automatically. Historical vetoes remain readable until a person decides.
use super::auto_tags::CONTENT_RATING_SQL;
use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::{
    characters::{Error, Result},
    models::AssetSummary,
    Library,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetCount {
    pub target_id: String,
    pub target_name: String,
    pub series_id: String,
    pub series_name: String,
    pub count: usize,
    pub sample_asset_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesCount {
    pub series_id: String,
    pub series_name: String,
    pub count: usize,
}
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Pair count (one image can belong to several targets).
    pub count: usize,
    pub targets: Vec<TargetCount>,
    pub series: Vec<SeriesCount>,
    pub sample_asset_ids: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub preview_token: String,
    pub recommend: Summary,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaggerReviewCounts {
    /// Pending `(target, asset)` pairs shown by the ordinary paged review.
    pub total: i64,
    pub recommendation: i64,
    pub veto: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaggerReviewEvidence {
    pub source: &'static str,
    pub reason: String,
    pub pixai_score: f64,
    pub canary_score: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaggerReviewCrop {
    pub r#box: [f64; 4],
    pub distance: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaggerReviewItem {
    pub asset: AssetSummary,
    pub series_id: String,
    pub target_id: String,
    pub target_name: String,
    pub target_fingerprint: String,
    pub evidence: TaggerReviewEvidence,
    pub crop: Option<TaggerReviewCrop>,
}

struct PendingReviewRow {
    asset: AssetSummary,
    series_id: String,
    target_id: String,
    target_name: String,
    reason: String,
    pixai_score: f64,
    canary_score: f64,
    scan_result: Option<String>,
}

/// The ordinary review page attaches this exact evidence shape to tagger predictions.
fn tagger_evidence(reason: String, pixai_score: f64, canary_score: f64) -> TaggerReviewEvidence {
    TaggerReviewEvidence {
        source: "tagger",
        reason,
        pixai_score,
        canary_score,
    }
}

/// Candidate rows and complete asset summaries are read together so the desktop tagger review
/// does not page every series. Ties on `collected_at` keep the review page's asset-id order.
const TAGGER_REVIEW_ITEMS_SQL: &str = r#"
SELECT asset.id, asset.title, asset.original_name, asset.relative_path,
       asset.thumbnail_relative_path, asset.byte_size, asset.width, asset.height,
       asset.collected_at, asset.favorite, asset.source_url, asset.media_kind,
       video.duration_ms, video.preparation_state, video.scrub_frame_count,
       asset.source_published_at, asset.creator_name, asset.creator_handle,
       asset.creator_url, asset.import_source, asset.import_batch_id,
       asset.original_modified_at,
       q.series_id, t.id, t.display_name, q.reason, q.pixai_score, q.canary_score,
       (SELECT p.result_json
        FROM character_autotag_evidence e
        CROSS JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.target_id=t.id
        CROSS JOIN character_autotag_jobs j ON j.asset_id=e.asset_id AND j.source_generation=e.source_generation
        WHERE e.asset_id=asset.id AND e.content_hash=asset.content_hash
          AND p.series_id=q.series_id AND j.state<>'superseded'
        ORDER BY e.generation DESC LIMIT 1)
, {CONTENT_RATING_SQL} AS content_rating
FROM character_tagger_pending q
JOIN character_targets t ON t.id=q.target_id
JOIN character_folder_order o ON o.target_id=t.id
JOIN assets asset ON asset.id=q.asset_id
LEFT JOIN video_assets video ON video.asset_id=asset.id
ORDER BY q.series_id, o.position, t.id, asset.collected_at DESC, asset.id
"#;

const TAGGER_REVIEW_FINGERPRINTS_SQL: &str = r#"
WITH RECURSIVE targets AS (
    SELECT * FROM character_targets WHERE id IN (SELECT value FROM json_each(?1))
), scope(target_id,id) AS (
    SELECT t.id,c.id FROM targets t JOIN classification_entries c ON c.id=t.series_classification_id
    UNION SELECT s.target_id,c.id FROM scope s JOIN classification_entries c ON c.parent_id=s.id
)
SELECT t.id,t.series_classification_id,t.enabled,t.manual_only,
       r.slot,r.asset_id,r.asset_hash,a.content_hash,a.relative_path,
       COALESCE(a.status='normal' AND a.media_kind='image' AND EXISTS(
           SELECT 1 FROM asset_classifications ac JOIN scope s ON s.id=ac.classification_id
           WHERE s.target_id=t.id AND ac.asset_id=a.id),0),
       region.asset_hash,region.baseline_fingerprint,region.bounds_json
FROM targets t
LEFT JOIN character_references r ON r.target_id=t.id
LEFT JOIN assets a ON a.id=r.asset_id
LEFT JOIN character_reference_regions region ON region.target_id=t.id AND region.asset_id=r.asset_id
ORDER BY t.id,r.slot
"#;

/// Invalid/whole-image evidence must not suggest a particular person.
fn review_crop(result: Option<&str>, width: u32, height: u32) -> Option<TaggerReviewCrop> {
    if width == 0 || height == 0 {
        return None;
    }
    let result: serde_json::Value = serde_json::from_str(result?).ok()?;
    let evidence = result.get("evidence")?;
    if evidence["wholeFallback"] == true {
        return None;
    }
    let index = usize::try_from(evidence["bestQueryCrop"].as_u64()?).ok()?;
    let bounds = evidence["queryBoxes"].as_array()?.get(index)?.as_array()?;
    if bounds.len() != 4 {
        return None;
    }
    let mut normalized = [0.; 4];
    for (i, value) in bounds.iter().enumerate() {
        let value = value.as_f64()?;
        if !value.is_finite() {
            return None;
        }
        normalized[i] = (value
            / if i % 2 == 0 {
                width as f64
            } else {
                height as f64
            })
        .clamp(0., 1.);
    }
    if normalized[0] >= normalized[2]
        || normalized[1] >= normalized[3]
        || normalized == [0., 0., 1., 1.]
    {
        return None;
    }
    let distance = evidence["distance"].as_f64().filter(|d| d.is_finite())?;
    Some(TaggerReviewCrop {
        r#box: normalized,
        distance,
    })
}

#[derive(Debug, Serialize)]
struct Pair {
    target_id: String,
    target_name: String,
    series_id: String,
    series_name: String,
    asset_id: String,
    asset_hash: String,
    pixai: f64,
}

// A character may have several matching tags (for example, a costume).
// Rank the pair once by its strongest PixAI score, before counting or applying it.
const PAIRS_SQL: &str = r#"
WITH seeds AS (
 SELECT m.target_id,s.asset_id,MAX(s.score) AS pixai
 FROM asset_tagger_character_scores s
 JOIN character_target_tagger_tags m ON m.tag=s.tag
 WHERE s.source='pixai' AND s.score>=0.85
 GROUP BY m.target_id,s.asset_id
)
SELECT t.id,t.display_name,t.series_classification_id,c.name,a.id,a.content_hash,seed.pixai
 FROM seeds seed
 JOIN character_targets t ON t.id=seed.target_id AND t.role='character'
 JOIN classification_entries c ON c.id=t.series_classification_id
 JOIN assets a ON a.id=seed.asset_id AND a.status='normal' AND a.media_kind='image' AND a.import_source IS NOT 'favorite_cover'
 JOIN asset_tagger_coverage p ON p.asset_id=seed.asset_id AND p.source='pixai'
 WHERE EXISTS(SELECT 1 FROM character_target_tagger_tags m JOIN tagger_character_vocabulary v ON v.tag=m.tag WHERE m.target_id=t.id AND v.source='pixai')
 AND NOT EXISTS(SELECT 1 FROM character_tagger_candidates q WHERE q.target_id=t.id AND q.asset_id=a.id AND q.asset_hash=a.content_hash)
 AND NOT EXISTS(SELECT 1 FROM asset_routing_state r
    JOIN character_autotag_jobs j ON j.asset_id=r.asset_id AND j.content_hash=a.content_hash AND j.state='completed'
    JOIN character_autotag_evidence e ON e.asset_id=j.asset_id AND e.generation=j.generation
    JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.target_id=t.id
    WHERE r.asset_id=a.id AND r.assignment_source='auto_work_tag' AND e.id GLOB 'autotag:active:*'
      AND json_extract(p.result_json,'$.state')='unmatched')
 AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=t.series_classification_id AND x.asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders f ON f.id=ac.classification_id WHERE ac.asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM character_decisions d WHERE d.target_id=t.id AND d.source_asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=t.id AND r.asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM character_learned_references r WHERE r.target_id=t.id AND r.asset_id=a.id)
 ORDER BY t.id,a.id
"#;

fn summary(pairs: &[Pair]) -> Summary {
    let mut targets = BTreeMap::<String, TargetCount>::new();
    let mut series = BTreeMap::<String, SeriesCount>::new();
    let mut samples = BTreeSet::new();
    for pair in pairs {
        let t = targets
            .entry(pair.target_id.clone())
            .or_insert_with(|| TargetCount {
                target_id: pair.target_id.clone(),
                target_name: pair.target_name.clone(),
                series_id: pair.series_id.clone(),
                series_name: pair.series_name.clone(),
                count: 0,
                sample_asset_ids: Vec::new(),
            });
        t.count += 1;
        if t.sample_asset_ids.len() < 20 {
            t.sample_asset_ids.push(pair.asset_id.clone());
        }
        series
            .entry(pair.series_id.clone())
            .or_insert_with(|| SeriesCount {
                series_id: pair.series_id.clone(),
                series_name: pair.series_name.clone(),
                count: 0,
            })
            .count += 1;
        if samples.len() < 20 {
            samples.insert(pair.asset_id.clone());
        }
    }
    Summary {
        count: pairs.len(),
        targets: targets.into_values().collect(),
        series: series.into_values().collect(),
        sample_asset_ids: samples.into_iter().collect(),
    }
}

fn recommendation_pairs(c: &Connection) -> Result<Vec<Pair>> {
    let mut statement = c.prepare(PAIRS_SQL)?;
    let rows = statement.query_map([], |row| {
        Ok(Pair {
            target_id: row.get(0)?,
            target_name: row.get(1)?,
            series_id: row.get(2)?,
            series_name: row.get(3)?,
            asset_id: row.get(4)?,
            asset_hash: row.get(5)?,
            pixai: row.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn preview_in(c: &Connection, pairs: &[Pair]) -> Result<Preview> {
    let mut hash = Sha256::new();
    hash.update(b"pixai-review-v3:0.85");
    hash.update(super::library_id_on(c)?.as_bytes());
    hash.update(serde_json::to_vec(pairs)?);
    // Also bind the inputs: equal counts/pairs after reimport, score changes below
    // thresholds, renamed mappings, reference changes and decisions on other pairs
    // must not authorize application of an older preview. These are metadata reads.
    for sql in [
        "SELECT json_array(asset_id,source,tag,score) FROM asset_tagger_character_scores WHERE source='pixai' ORDER BY asset_id,source,tag",
        "SELECT json_array(asset_id,source) FROM asset_tagger_coverage WHERE source='pixai' ORDER BY asset_id,source",
        "SELECT json_array(source,tag) FROM tagger_character_vocabulary WHERE source='pixai' ORDER BY source,tag",
        "SELECT json_array(target_id,tag) FROM character_target_tagger_tags ORDER BY target_id,tag",
        "SELECT json_array(target_id,asset_id,asset_hash,reason,pixai_score) FROM character_tagger_candidates ORDER BY target_id,asset_id",
        "SELECT json_array(id,revision,display_name,series_classification_id,enabled) FROM character_targets ORDER BY id",
        "SELECT json_array(target_id,asset_id,asset_hash) FROM character_references ORDER BY target_id,slot",
        "SELECT json_array(target_id,asset_id,asset_hash,provenance) FROM character_learned_references ORDER BY target_id,asset_id",
        "SELECT json_array(id,content_hash,status,media_kind) FROM assets ORDER BY id",
        "SELECT json_array(asset_id,classification_id) FROM asset_classifications ORDER BY asset_id,classification_id",
        "SELECT json_array(id,parent_id,name) FROM classification_entries ORDER BY id",
        "SELECT json_array(series_id,asset_id) FROM character_series_asset_exclusions ORDER BY series_id,asset_id",
        "SELECT json_array(id) FROM character_excluded_folders ORDER BY id",
        "SELECT json_array(COALESCE(MAX(sequence),0)) FROM character_decisions",
    ] {
        hash.update(sql.as_bytes());
        let mut statement = c.prepare(sql)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let value: String = row.get(0)?;
            hash.update(value.as_bytes()); hash.update(b"\n");
        }
    }
    Ok(Preview {
        preview_token: hash.finalize().iter().map(|b| format!("{b:02x}")).collect(),
        recommend: summary(pairs),
    })
}

impl Library {
    /// Exact Home counts without materializing assets or paging every character series.
    pub fn tagger_review_counts(&self) -> Result<TaggerReviewCounts> {
        Ok(self.connection()?.query_row(
            "SELECT COUNT(*),
                    COALESCE(SUM(reason='recommendation'), 0),
                    COALESCE(SUM(reason='veto'), 0)
             FROM character_tagger_pending",
            [],
            |row| {
                Ok(TaggerReviewCounts {
                    total: row.get(0)?,
                    recommendation: row.get(1)?,
                    veto: row.get(2)?,
                })
            },
        )?)
    }

    /// Reads the complete pending tagger projection in one candidate/asset query.
    pub fn tagger_review_items(&self) -> Result<Vec<TaggerReviewItem>> {
        let connection = self.connection()?;
        let rows = connection
            .prepare(&TAGGER_REVIEW_ITEMS_SQL.replace("{CONTENT_RATING_SQL}", CONTENT_RATING_SQL))?
            .query_map([], |row| {
                Ok(PendingReviewRow {
                    asset: super::query::asset_summary_from_row(row)?,
                    series_id: row.get(22)?,
                    target_id: row.get(23)?,
                    target_name: row.get(24)?,
                    reason: row.get(25)?,
                    pixai_score: row.get(26)?,
                    canary_score: row.get(27)?,
                    scan_result: row.get(28)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        // Pairs the taggers settled by agreement need no person (the same set the 확인 counts
        // leave out).
        drop(connection);
        let agreed = self.agreed_pairs(
            &rows
                .iter()
                .map(|row| (row.target_id.as_str(), row.asset.id.as_str()))
                .collect::<Vec<_>>(),
        )?;
        let rows = rows
            .into_iter()
            .filter(|row| !agreed.contains(&(row.target_id.clone(), row.asset.id.clone())))
            .collect::<Vec<_>>();

        let ids = rows
            .iter()
            .map(|row| row.target_id.clone())
            .collect::<BTreeSet<_>>();
        let fingerprints =
            self.tagger_review_fingerprints(&*self.connection()?, &serde_json::to_string(&ids)?)?;
        rows.into_iter()
            .map(|row| {
                let target_fingerprint = fingerprints
                    .get(&row.target_id)
                    .ok_or(Error::NotFound)?
                    .clone();
                // A saved scan can supply a crop even for an older pending pair.
                let crop = review_crop(
                    row.scan_result.as_deref(),
                    row.asset.width,
                    row.asset.height,
                );
                Ok(TaggerReviewItem {
                    crop,
                    asset: row.asset,
                    series_id: row.series_id,
                    target_id: row.target_id,
                    target_name: row.target_name,
                    target_fingerprint,
                    evidence: tagger_evidence(row.reason, row.pixai_score, row.canary_score),
                })
            })
            .collect()
    }

    /// Match the manual-decision fingerprint without loading every target and its learned
    /// references separately. Only anchor references participate in that fingerprint.
    fn tagger_review_fingerprints(
        &self,
        connection: &Connection,
        ids: &str,
    ) -> Result<BTreeMap<String, String>> {
        let mut statement = connection.prepare(TAGGER_REVIEW_FINGERPRINTS_SQL)?;
        let mut rows = statement.query([ids])?;
        let mut targets = BTreeMap::<
            String,
            (
                Option<String>,
                bool,
                bool,
                Vec<super::characters::Reference>,
            ),
        >::new();
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let target =
                targets
                    .entry(id)
                    .or_insert((row.get(1)?, row.get(2)?, row.get(3)?, Vec::new()));
            let Some(slot) = row.get::<_, Option<u32>>(4)? else {
                continue;
            };
            let asset_id: Option<String> = row.get(5)?;
            let asset_hash: String = row.get(6)?;
            let current_hash: Option<String> = row.get(7)?;
            let path: Option<String> = row.get(8)?;
            let eligible: bool = row.get(9)?;
            let status = if asset_id.is_none() {
                "missing_asset"
            } else if !eligible {
                "ineligible"
            } else if current_hash.as_deref() != Some(&asset_hash) {
                "changed_content"
            } else if path
                .as_deref()
                .is_none_or(|path| self.open_library_media(path).is_err())
            {
                "missing_file"
            } else {
                "ready"
            };
            let region = row
                .get::<_, Option<String>>(10)?
                .map(|hash| -> Result<_> {
                    Ok(super::character_reference_regions::RegionBinding {
                        content_hash: hash,
                        baseline_fingerprint: row.get(11)?,
                        bounds: serde_json::from_str(&row.get::<_, String>(12)?)?,
                    })
                })
                .transpose()?;
            target.3.push(super::characters::Reference {
                slot,
                asset_id,
                asset_hash,
                status,
                region,
            });
        }
        targets
            .into_iter()
            .map(|(id, (series, enabled, manual_only, references))| {
                let fingerprint = super::characters::target_fingerprint(
                    &id,
                    series.as_deref(),
                    enabled,
                    manual_only,
                    &references,
                )?;
                Ok((id, fingerprint))
            })
            .collect()
    }

    pub fn preview_tagger_review(&self) -> Result<Preview> {
        let mut c = self.connection()?;
        let tx = c.transaction()?;
        preview_in(&tx, &recommendation_pairs(&tx)?)
    }

    pub fn apply_tagger_review(&self, expected_preview_token: &str) -> Result<Preview> {
        let mut c = self.connection()?;
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let pairs = recommendation_pairs(&tx)?;
        let preview = preview_in(&tx, &pairs)?;
        if preview.preview_token != expected_preview_token {
            return Err(Error::Stale);
        }
        self.apply_recommendations(&tx, &pairs)?;
        tx.commit()?;
        Ok(preview)
    }

    // No human preview intervenes during an inbox import. Read and write one snapshot.
    pub(super) fn apply_imported_recommendations(&self, c: &mut Connection) -> Result<usize> {
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let pairs = recommendation_pairs(&tx)?;
        self.apply_recommendations(&tx, &pairs)?;
        // A late copyright tag may be the only new signal. Only consider
        // first-import evidence from this policy, never historical scans.
        let work_only = tx.prepare(
            "SELECT e.asset_id FROM character_autotag_evidence e
             JOIN character_autotag_jobs j ON j.asset_id=e.asset_id AND e.generation=j.generation
             WHERE e.id GLOB 'autotag:active:*' AND j.state='completed'
               AND NOT EXISTS(SELECT 1 FROM asset_routing_state s WHERE s.asset_id=e.asset_id
                 AND s.assignment_source IN ('auto_work_tag','user_corrected'))
               AND EXISTS(SELECT 1 FROM asset_auto_tags q JOIN auto_tag_vocabulary v USING(tag)
                 WHERE q.asset_id=e.asset_id AND v.category='copyright' AND q.score>=0.85)")?
            .query_map([], |r| r.get::<_,String>(0))?
            .collect::<std::result::Result<Vec<_>,_>>()?;
        for id in work_only {
            self.apply_active_import(&tx, &id)?;
        }
        tx.commit()?;
        Ok(pairs.len())
    }

    fn apply_recommendations(&self, tx: &rusqlite::Transaction<'_>, pairs: &[Pair]) -> Result<()> {
        let now = chrono::Utc::now().to_rfc3339();
        // The original schema requires a Canary score even for PixAI-only recommendations.
        let mut insert = tx.prepare(
            "INSERT INTO character_tagger_candidates
             (target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
             VALUES(?1,?2,?3,'recommendation',?4,0.0,?5)
             ON CONFLICT(target_id,asset_id) DO UPDATE SET
               asset_hash=excluded.asset_hash,reason=excluded.reason,pixai_score=excluded.pixai_score,
               canary_score=excluded.canary_score,created_at=excluded.created_at",
        )?;
        let mut changed = BTreeSet::new();
        for pair in pairs {
            insert.execute(params![
                pair.target_id,
                pair.asset_id,
                pair.asset_hash,
                pair.pixai,
                now
            ])?;
            changed.insert(pair.asset_id.as_str());
        }
        drop(insert);
        for asset_id in changed {
            self.apply_active_import(tx, asset_id)?;
            super::character_autotag::reopen_character_review(tx, asset_id)?;
        }
        self.publish_agreed_pairs_in(tx)?;
        Ok(())
    }
}

/// Called by the ordinary review reader. Tagger evidence survives model reruns,
/// target fingerprint changes and later raw-tag imports until a human decides.
pub(super) fn pending_predictions(
    c: &Connection,
    series: &str,
    ids: &str,
) -> Result<BTreeMap<(String, String), serde_json::Value>> {
    Ok(c.prepare(
        "SELECT asset_id,target_id,reason,pixai_score,canary_score FROM character_tagger_pending
        WHERE series_id=?1 AND asset_id IN (SELECT value FROM json_each(?2))",
    )?
    .query_map(params![series, ids], |r| {
        let reason = r.get::<_, String>(2)?;
        Ok((
            (r.get(0)?, r.get(1)?),
            serde_json::json!(tagger_evidence(reason, r.get(3)?, r.get(4)?)),
        ))
    })?
    .collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
#[path = "tagger_review_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "tagger_import_tests.rs"]
mod import_tests;
