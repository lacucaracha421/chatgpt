//! Recomputable scan state; human decisions are owned by characters.rs.
use super::{
    characters::{self, Error, Result, Target},
    Library,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[path = "character_review.rs"]
mod review;
pub use review::{ReviewPage, ReviewQuery};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanStatus {
    pub automatic: bool,
    pub automatic_queued: usize,
    pub id: String,
    pub target_id: String,
    pub target_fingerprint: String,
    pub runtime_fingerprint: Option<String>,
    pub state: String,
    pub total: usize,
    pub completed: usize,
    pub errors: usize,
    pub reused: usize,
    pub cache_hits: u64,
    pub extractions: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub asset_id: String,
    pub content_hash: String,
    pub state: String,
    pub evidence: Option<Value>,
    pub error: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct ScanState {
    status: Option<ScanStatus>,
    cancel: Arc<AtomicBool>,
    results: BTreeMap<String, ScanResult>,
    previous: BTreeMap<String, (ScanStatus, BTreeMap<String, ScanResult>)>,
}

#[derive(Clone)]
struct ScanInput {
    id: String,
    hash: String,
    path: String,
}

impl Library {
    pub fn character_scan_status(&self) -> Option<ScanStatus> {
        self.character_scan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .status
            .clone()
    }

    #[cfg(test)]
    pub fn character_scan_runs(&self) -> Vec<ScanStatus> {
        let state = self
            .character_scan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state
            .previous
            .values()
            .map(|(status, _)| status.clone())
            .chain(state.status.clone())
            .collect()
    }

    pub fn cancel_character_scan(&self, id: &str) -> Result<ScanStatus> {
        let mut state = self
            .character_scan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.status.as_ref().is_none_or(|s| s.id != id) {
            return Err(Error::Stale);
        }
        state.cancel.store(true, Ordering::Release);
        let status = state.status.as_mut().unwrap();
        if status.state == "running" {
            status.state = "cancelling".into();
        }
        Ok(status.clone())
    }

    pub(crate) fn stop_character_scan(&self) {
        self.stop_character_incremental();
        self.character_scan
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cancel
            .store(true, Ordering::Release);
    }

    #[cfg(test)]
    pub fn character_scan_results(
        &self,
        id: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ScanResult>> {
        if !(1..=200).contains(&limit) {
            return Err(Error::Invalid("조회 개수가 올바르지 않습니다."));
        }
        let (status, mut rows) = {
            let state = self
                .character_scan
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (status, results) = state.find(id).ok_or(Error::Stale)?;
            let status = status.clone();
            let rows = results
                .iter()
                .filter(|(key, _)| after.is_none_or(|a| key.as_str() > a))
                .take(limit)
                .map(|(_, row)| row.clone())
                .collect::<Vec<_>>();
            (status, rows)
        };
        let target = self.get_character_target(&status.target_id)?;
        let stale = target.fingerprint != status.target_fingerprint
            || self.reference_inputs(&target).is_err();
        for row in &mut rows {
            let current = self
                .current_input_mode(&target, &row.asset_id, status.automatic)
                .and_then(|input| {
                    if input.hash != row.content_hash {
                        return Err(Error::Stale);
                    }
                    if row.evidence.is_some() {
                        self.verify_input(&input)?;
                    }
                    Ok(())
                });
            if stale || current.is_err() {
                row.state = "stale".into();
                row.evidence = None;
            }
        }
        Ok(rows)
    }

    fn current_input(&self, target: &Target, id: &str) -> Result<ScanInput> {
        self.current_input_mode(target, id, false)
    }

    fn current_input_mode(&self, target: &Target, id: &str, automatic: bool) -> Result<ScanInput> {
        let connection = self.connection()?;
        let (hash, path) = super::character_hub::candidate_image_mode(
            &connection,
            target
                .series_classification_id
                .as_deref()
                .ok_or(Error::Stale)?,
            id,
            automatic,
        )?;
        Ok(ScanInput {
            id: id.into(),
            hash,
            path,
        })
    }

    fn verify_input(&self, input: &ScanInput) -> Result<()> {
        let mut file = self.open_library_media(&input.path)?.file;
        let mut digest = Sha256::new();
        let mut bytes = [0u8; 65536];
        loop {
            let count = file.read(&mut bytes)?;
            if count == 0 {
                break;
            }
            digest.update(&bytes[..count]);
        }
        let hash: String = digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if hash != input.hash {
            return Err(Error::Stale);
        }
        Ok(())
    }

    fn reference_inputs(&self, target: &Target) -> Result<Vec<ScanInput>> {
        if !target.ready {
            return Err(Error::Stale);
        }
        target
            .usable_references()
            .map(|reference| {
                let input =
                    self.current_input(target, reference.asset_id.as_deref().ok_or(Error::Stale)?)?;
                if input.hash != reference.asset_hash {
                    return Err(Error::Stale);
                }
                self.verify_input(&input)?;
                Ok(input)
            })
            .collect()
    }

    #[cfg(test)]
    fn character_scan_inputs(&self, target: &Target) -> Result<Vec<ScanInput>> {
        self.character_scan_inputs_mode(target, false)
    }

    #[cfg(test)]
    fn character_scan_inputs_mode(
        &self,
        target: &Target,
        automatic: bool,
    ) -> Result<Vec<ScanInput>> {
        let inputs = {
            let connection = self.connection()?;
            let mut statement = connection.prepare("WITH RECURSIVE scope(id) AS (
                SELECT id FROM classification_entries WHERE id=?1 UNION
                SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id),
                ancestors(id,parent_id) AS (SELECT id,parent_id FROM classification_entries WHERE id=?1 UNION ALL
                SELECT c.id,c.parent_id FROM classification_entries c JOIN ancestors p ON c.id=p.parent_id)
                SELECT a.id,a.content_hash,a.relative_path FROM assets a
                WHERE a.status='normal' AND a.media_kind='image'
                AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND  (ac.classification_id IN (SELECT id FROM scope) OR (?3 AND ac.classification_id IN (SELECT id FROM ancestors WHERE parent_id IS NULL))))
                AND NOT EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders e ON e.id=ac.classification_id WHERE ac.asset_id=a.id)
                AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=?1 AND x.asset_id=a.id)
                AND NOT EXISTS(SELECT 1 FROM character_references r WHERE r.target_id=?2 AND r.asset_id=a.id) ORDER BY a.id")?;
            let rows = statement
                .query_map(
                    params![target.series_classification_id, target.id, automatic],
                    |r| {
                        Ok(ScanInput {
                            id: r.get(0)?,
                            hash: r.get(1)?,
                            path: r.get(2)?,
                        })
                    },
                )?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        Ok(inputs)
    }
}

impl ScanState {
    fn find(&self, id: &str) -> Option<(&ScanStatus, &BTreeMap<String, ScanResult>)> {
        self.status
            .as_ref()
            .filter(|s| s.id == id)
            .map(|s| (s, &self.results))
            .or_else(|| {
                self.previous
                    .values()
                    .find(|(s, _)| s.id == id)
                    .map(|(s, r)| (s, r))
            })
    }
}

impl Library {
    pub(super) fn checked_character_evidence(
        &self,
        connection: &rusqlite::Connection,
        target: &Target,
        request: &characters::DecisionRequest,
    ) -> Result<BTreeMap<String, Value>> {
        let id = request.scan_id.as_deref().ok_or(Error::Stale)?;
        let (status, rows) = if id.starts_with("autotag:") {
            let (status, row) = super::character_autotag::evidence_row(connection, id, &target.id)?
                .ok_or(Error::Stale)?;
            if request.asset_ids.iter().any(|asset| asset != &row.asset_id) {
                return Err(Error::Stale);
            }
            (status, vec![row])
        } else {
            let state = self
                .character_scan
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (status, rows) = state.find(id).ok_or(Error::Stale)?;
            (
                status.clone(),
                request
                    .asset_ids
                    .iter()
                    .map(|id| rows.get(id).cloned().ok_or(Error::Stale))
                    .collect::<Result<Vec<_>>>()?,
            )
        };
        if status.target_id != target.id
            || status.target_fingerprint != target.fingerprint
            || status.runtime_fingerprint != request.baseline_fingerprint
            || !target.ready
        {
            return Err(Error::Stale);
        }
        let series = target
            .series_classification_id
            .as_deref()
            .ok_or(Error::Stale)?;
        for reference in target.usable_references() {
            let id = reference.asset_id.as_deref().ok_or(Error::Stale)?;
            let (hash, path) = characters::scoped_image(connection, series, id)?;
            if hash != reference.asset_hash {
                return Err(Error::Stale);
            }
            self.verify_input(&ScanInput {
                id: id.into(),
                hash,
                path,
            })?;
        }
        rows.into_iter().map(|row| {
            if !matches!(row.state.as_str(), "recommended" | "unmatched") { return Err(Error::Stale); }
            let (hash,path) = super::character_hub::candidate_image_mode(connection,series,&row.asset_id,status.automatic)?;
            if hash != row.content_hash { return Err(Error::Stale); }
            self.verify_input(&ScanInput {id:row.asset_id.clone(),hash,path})?;
            let evidence = row.evidence.ok_or(Error::Stale)?;
            if !super::character_reference_regions::selections_match(&evidence, target) { return Err(Error::Stale); }
            // Manual review may retain its original evidence when new exemplars are
            // added. Every exemplar actually used is still checked below.
            if let Some(learned) = evidence["learnedReferences"].as_array() {
                for reference in learned {
                    let learned_id = reference["assetId"].as_str().ok_or(Error::Stale)?;
                    let learned_hash = reference["assetHash"].as_str().ok_or(Error::Stale)?;
                    let path: Option<String> = connection.query_row("SELECT a.relative_path FROM character_learned_references l JOIN assets a ON a.id=l.asset_id WHERE l.target_id=?1 AND l.asset_id=?2 AND l.asset_hash=?3 AND a.content_hash=?3 AND a.status='normal' AND a.media_kind='image'", params![target.id,learned_id,learned_hash], |row| row.get(0)).optional()?;
                    let path = path.ok_or(Error::Stale)?;
                    self.verify_input(&ScanInput {id:learned_id.into(),hash:learned_hash.into(),path})?;
                }
            }
            Ok((row.asset_id, json!({"scanId":id,"runtimeFingerprint":status.runtime_fingerprint,"prediction":evidence,"references":target.usable_references().collect::<Vec<_>>()})))
        }).collect()
    }
}

#[cfg(test)]
#[path = "character_scan_tests.rs"]
mod tests;

/// Automatic publication is deliberately stricter than recommendation. The six-reference
/// support floor remains, and a 2026-09-13 read-only in-sample replay over 1,081 manually
/// reviewed pairs improved precision from 0.750 to 0.991 when the sixth-smallest distance
/// also had to be <= 0.16 (recall 0.435 -> 0.341). Replaying 1,414 historical automatic
/// snapshots kept 13 of 410 later-rejected pairs with support alone and 0 with this distance
/// gate. This only moves uncertain pairs to review; recommendation inference is unchanged.
pub(super) const AUTOMATIC_REFERENCE_SUPPORT: usize = 6;
pub(super) const AUTOMATIC_MAX_SIXTH_DISTANCE: f64 = 0.16;
// Distances, not confidence probabilities. Compare the rival's recommendation-level
// support to the winner's weakest required automatic support on the same person.
pub(super) const AUTOMATIC_COMPETITOR_MARGIN: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct AutomaticRegion {
    pub bounds: [f64; 4],
    pub sixth_distance: f64,
}

fn sorted_reference_distances(row: &Value) -> Option<Vec<f64>> {
    let mut distances = row["referenceDistances"]
        .as_array()?
        .iter()
        .map(Value::as_f64)
        .collect::<Option<Vec<_>>>()?;
    if distances.iter().any(|value| !value.is_finite()) {
        return None;
    }
    let votes = row["matchedReferences"].as_array()?;
    let mut seen = std::collections::BTreeSet::new();
    for vote in votes {
        let index = usize::try_from(vote.as_u64()?).ok()?;
        if index >= distances.len() || !seen.insert(index) {
            return None;
        }
    }
    distances.sort_by(f64::total_cmp);
    Some(distances)
}

pub(super) fn automatic_evidence_regions(evidence: Option<&Value>) -> Option<Vec<AutomaticRegion>> {
    let e = evidence?;
    if e["passed"] != true || e["wholeFallback"] == true {
        return None;
    }
    let boxes = e["queryBoxes"].as_array()?;
    let mut regions = Vec::new();
    for (index, row) in e["evidence"].as_array()?.iter().enumerate() {
        if row["matchedReferences"].as_array()?.len() < AUTOMATIC_REFERENCE_SUPPORT {
            continue;
        }
        let distances = sorted_reference_distances(row)?;
        if distances.len() < AUTOMATIC_REFERENCE_SUPPORT {
            return None;
        }
        if distances[AUTOMATIC_REFERENCE_SUPPORT - 1] > AUTOMATIC_MAX_SIXTH_DISTANCE {
            continue;
        }
        regions.push(AutomaticRegion {
            bounds: box_region(boxes.get(index)?)?,
            sixth_distance: distances[AUTOMATIC_REFERENCE_SUPPORT - 1],
        });
    }
    Some(regions)
}

/// Missing or malformed evidence cannot prove a competitor safely weaker.
/// Every overlapping recommendation must clear the gap; two automatic-strength
/// candidates always remain ambiguous, even when one has a much lower distance.
pub(super) fn competitor_allows_automatic(
    winner: &AutomaticRegion,
    evidence: Option<&Value>,
) -> Option<bool> {
    let e = evidence?;
    if e["wholeFallback"] != false || !e["passed"].is_boolean() {
        return None;
    }
    let boxes = e["queryBoxes"].as_array()?;
    let rows = e["evidence"].as_array()?;
    if boxes.is_empty() || boxes.len() != rows.len() {
        return None;
    }
    for (value, row) in boxes.iter().zip(rows) {
        let region = box_region(value)?;
        let support = row["matchedReferences"].as_array()?.len();
        if support < 2 {
            continue;
        }
        if e["passed"] != true {
            return None;
        }
        let distances = sorted_reference_distances(row)?;
        if !same_person(&winner.bounds, &region) {
            continue;
        }
        let strong = support >= AUTOMATIC_REFERENCE_SUPPORT
            && distances[AUTOMATIC_REFERENCE_SUPPORT - 1] <= AUTOMATIC_MAX_SIXTH_DISTANCE;
        if strong || distances[1] < winner.sixth_distance + AUTOMATIC_COMPETITOR_MARGIN {
            return Some(false);
        }
    }
    Some(true)
}

// Compare geometry as well as crop indexes: duplicate/overlapping detections are one person.
pub(super) fn evidence_regions(evidence: Option<&Value>, minimum: usize) -> Option<Vec<[f64; 4]>> {
    let e = evidence?;
    if e["wholeFallback"] == true {
        return None;
    }
    let boxes = e["queryBoxes"].as_array()?;
    let mut regions = Vec::new();
    for (index, row) in e["evidence"].as_array()?.iter().enumerate() {
        if row["matchedReferences"].as_array()?.len() < minimum {
            continue;
        }
        regions.push(box_region(boxes.get(index)?)?);
    }
    Some(regions)
}

pub(super) fn box_region(value: &Value) -> Option<[f64; 4]> {
    let b = value.as_array()?;
    if b.len() != 4 {
        return None;
    }
    let region = [
        b[0].as_f64()?,
        b[1].as_f64()?,
        b[2].as_f64()?,
        b[3].as_f64()?,
    ];
    (region.iter().all(|v| v.is_finite()) && region[2] > region[0] && region[3] > region[1])
        .then_some(region)
}

pub(super) fn same_person(a: &[f64; 4], b: &[f64; 4]) -> bool {
    let intersection =
        (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let smaller = ((a[2] - a[0]) * (a[3] - a[1])).min((b[2] - b[0]) * (b[3] - b[1]));
    intersection / smaller >= 0.5
}
