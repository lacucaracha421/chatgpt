//! PC review trial. One policy combines PixAI with S36 observations. It cannot publish.
use super::{PendingRow, ReviewRead, READ_BATCH_ROWS};
use crate::library::characters::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Visual {
    distance: f64,
    crop: usize,
    margin: Option<f64>,
    margin_crop: usize,
    positive_groups: usize,
    negative_groups: usize,
    contested: bool,
    head_distance: Option<f64>,
    pub(super) whole_distance: Option<f64>,
    haruka_score: Option<f64>,
    person_score: Option<f64>,
    verification: Option<Verification>,
}

impl Visual {
    pub(super) fn weak_body_match(self) -> bool {
        self.contested
            && self.head_distance.is_none()
            && self.whole_distance.is_none()
            && self.haruka_score.unwrap_or_default() < 0.35
            && self.person_score.unwrap_or_default() < 0.85
    }

    pub(super) fn head_review(bounds: [u32; 4], distance: f64) -> Self {
        Self {
            distance,
            verification: Some(Verification {
                bounds, personal: false, multiple: false, head_agreement: true,
            }),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
struct Verification {
    personal: bool,
    multiple: bool,
    #[serde(default)]
    head_agreement: bool,
    #[serde(rename = "box")]
    bounds: [u32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LocalHint {
    HeadAgreement,
    Personal,
    PerPerson,
    BothChecks,
    Agreement,
    Name,
    Similar,
    Head,
    WholeImage,
    Haruka,
    Feedback,
    Review,
    Later,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Rank {
    pub hint: LocalHint,
    strength: f64,
}

fn rank(pixai: Option<f64>, visual: Option<Visual>, prior: Option<f64>) -> Option<Rank> {
    if pixai.is_none() && visual.is_none() {
        return None;
    }
    let haruka = visual.and_then(|v| v.haruka_score);
    let visual = visual.filter(|v| v.positive_groups >= 3 && (0.0..=1.0).contains(&v.distance));
    // Old cache entries have only the original distance. Never flag them as agreement.
    let distance = visual.map(|v| v.distance).or(prior);
    let close = distance.is_some_and(|d| d <= 0.1085);
    let margin = visual
        .filter(|v| v.negative_groups >= 3)
        .and_then(|v| v.margin);
    let supported = visual.is_some_and(|v| !v.contested && v.crop == v.margin_crop)
        && margin.is_some_and(|m| m > 0.0);
    let (hint, strength) = if let Some(d) = visual.and_then(|v| v.whole_distance) {
        (LocalHint::WholeImage, -d)
    } else if let Some(p) = pixai.filter(|p| *p >= 0.85) {
        (
            if close && supported {
                LocalHint::Agreement
            } else {
                LocalHint::Name
            },
            p,
        )
    } else if close && !margin.is_some_and(|m| m <= 0.0) {
        (LocalHint::Similar, -distance?)
    } else if let Some(d) = visual
        .and_then(|v| v.head_distance)
        .filter(|d| (0.0..=0.16).contains(d))
    {
        (LocalHint::Head, -d)
    } else if let Some(score) = haruka.filter(|p| (0.35..=1.0).contains(p)) {
        (LocalHint::Haruka, score)
    } else if let Some(gap) = margin.filter(|m| *m > 0.0) {
        (LocalHint::Feedback, gap)
    } else if let Some(p) = pixai.filter(|p| *p >= 0.30) {
        (LocalHint::Review, p)
    } else if margin.is_some() {
        (LocalHint::Later, margin?)
    } else {
        return None;
    };
    Some(Rank { hint, strength })
}

// Keep the ordinary queue short without rejecting weak candidates. These tiers
// affect review only, never the automatic verdict or the verification list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Priority {
    Person,
    Supported,
    Legacy,
    Deferred,
}

fn priority(pixai: f64, visual: Option<Visual>) -> Priority {
    let Some(v) = visual else {
        return Priority::Legacy;
    };
    if v.person_score.is_some_and(|s| (0.85..=1.0).contains(&s)) {
        return Priority::Person;
    }
    let name = v.haruka_score.unwrap_or_default();
    if pixai >= 0.85
        || name >= 0.85
        || (name >= 0.60 && pixai >= 0.20)
        || v.head_distance.is_some_and(|d| (0.0..=0.10).contains(&d))
        || (v.positive_groups >= 3 && !v.contested && (0.0..=0.1085).contains(&v.distance)
            && v.crop == v.margin_crop && v.margin.is_some_and(|m| m > 0.0))
    {
        Priority::Supported
    } else {
        Priority::Deferred
    }
}

/// Only prioritize eligible pending pairs. Read the latest tags here because the nightly
/// import often arrives after the visual pass. Absent coverage is never a negative.
pub(super) fn prioritize(reader: &impl ReviewRead, pending: &mut [PendingRow]) -> Result<()> {
    for batch in pending.chunks_mut(READ_BATCH_ROWS) {
        let pairs = serde_json::to_string(
            &batch
                .iter()
                .map(|p| (&p.row.target_id, &p.row.asset_id))
                .collect::<Vec<_>>(),
        )?;
        let scores = reader.read(|c| {
            Ok(c.prepare(
                "SELECT CAST(j.key AS INTEGER), MAX(s.score)
                 FROM json_each(?1) j
                 CROSS JOIN character_target_tagger_tags t ON t.target_id=json_extract(j.value,'$[0]')
                 CROSS JOIN asset_tagger_character_scores s ON s.asset_id=json_extract(j.value,'$[1]')
                   AND s.source='pixai' AND s.tag=t.tag
                 JOIN asset_tagger_coverage a ON a.asset_id=s.asset_id AND a.source=s.source
                 GROUP BY j.key")?
                .query_map([pairs], |r| Ok((r.get::<_, u32>(0)? as usize, r.get::<_, f64>(1)?)))?
                .collect::<rusqlite::Result<HashMap<_,_>>>()?)
        })?;
        for (i, p) in batch.iter_mut().enumerate() {
            let pixai = scores.get(&i).copied();
            p.local = rank(pixai, p.row.visual, p.row.knn3);
            match priority(pixai.unwrap_or_default(), p.row.visual) {
                Priority::Person | Priority::Supported => p.folded = false,
                Priority::Legacy => {}
                Priority::Deferred => p.folded = true,
            }
        }
    }
    if pending.iter().all(|p| p.local.is_none()) {
        return Ok(());
    }
    let order = |p: &PendingRow| {
        let rank = p.local.unwrap_or(Rank {
            hint: LocalHint::Review,
            strength: 0.0,
        });
        let person = priority(0.0, p.row.visual) == Priority::Person;
        (p.folded, p.row.native_outcome == "accepted_automatic", !person, rank.hint)
    };
    pending.sort_by(|a, b| {
        order(a).cmp(&order(b)).then_with(|| {
            let strength = |p: &PendingRow| p.local.map_or(0.0, |r| r.strength);
            strength(b).total_cmp(&strength(a))
        })
    });
    Ok(())
}

/// Only the separate verification projection can use these flags. Recheck the
/// current name and target settings after a nightly import or a manual edit.
pub(super) fn select_verification(reader: &impl ReviewRead, pending: &mut Vec<PendingRow>) -> Result<()> {
    for batch in pending.chunks_mut(READ_BATCH_ROWS) {
        let pairs = serde_json::to_string(
            &batch.iter().map(|p| (&p.row.target_id, &p.row.asset_id)).collect::<Vec<_>>(),
        )?;
        let eligible = reader.read(|c| {
            Ok(c.prepare(
                "WITH pairs AS (
                    SELECT CAST(key AS INTEGER) i, json_extract(value,'$[0]') target,
                           json_extract(value,'$[1]') asset FROM json_each(?1)
                 )
                 SELECT p.i, EXISTS(
                    SELECT 1 FROM character_target_tagger_tags m
                    JOIN asset_tagger_character_scores s ON s.tag=m.tag AND s.source='pixai'
                    JOIN asset_tagger_coverage a ON a.asset_id=s.asset_id AND a.source=s.source
                    WHERE m.target_id=p.target AND s.asset_id=p.asset AND s.score>=0.98)
                 FROM pairs p JOIN character_targets t ON t.id=p.target
                 WHERE t.enabled=1 AND t.manual_only=0 AND t.role='character'
                   AND NOT EXISTS(SELECT 1 FROM character_references r
                                  WHERE r.target_id=t.id AND r.asset_id=p.asset)
                   AND NOT EXISTS(SELECT 1 FROM character_learned_references r
                                  WHERE r.target_id=t.id AND r.asset_id=p.asset)
                   AND NOT EXISTS(SELECT 1 FROM character_tagger_pending q
                                  WHERE q.target_id=t.id AND q.asset_id=p.asset AND q.reason='veto')
                   AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x
                                  WHERE x.series_id=t.series_classification_id AND x.asset_id=p.asset)"
            )?.query_map([pairs], |r| Ok((r.get::<_, u32>(0)? as usize, r.get::<_, bool>(1)?)))?
            .collect::<rusqlite::Result<HashMap<_,_>>>()?)
        })?;
        for (index, item) in batch.iter_mut().enumerate() {
            item.local = None;
            let Some(&strong) = eligible.get(&index) else { continue };
            let Some(v) = item.row.visual.and_then(|v| v.verification) else { continue };
            if item.row.native_outcome.starts_with("accepted") {
                continue;
            }
            let hint = match (v.personal, v.multiple && strong) {
                _ if v.head_agreement => LocalHint::HeadAgreement,
                (true, true) => LocalHint::BothChecks,
                (true, false) => LocalHint::Personal,
                (false, true) => LocalHint::PerPerson,
                _ => continue,
            };
            item.local = Some(Rank { hint, strength: 0.0 });
            item.folded = false;
            item.row.verdict = "recommended".into();
        }
    }
    pending.retain(|p| p.local.is_some());
    Ok(())
}

pub(super) fn verification_box(item: &PendingRow) -> Option<[f64; 4]> {
    match item.local?.hint {
        LocalHint::BothChecks | LocalHint::Personal | LocalHint::PerPerson | LocalHint::HeadAgreement => {}
        _ => return None,
    }
    let [x, y, right, bottom] = item.row.visual?.verification?.bounds;
    let (w, h) = (item.width, item.height);
    if x >= right || y >= bottom || right > w || bottom > h {
        return None;
    }
    Some([x as f64 / w as f64, y as f64 / h as f64, right as f64 / w as f64, bottom as f64 / h as f64])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_uncontested_same_person_support_can_confirm_a_name() {
        let v = Visual {
            distance: 0.08,
            crop: 1,
            margin: Some(0.05),
            margin_crop: 1,
            positive_groups: 4,
            negative_groups: 3,
            contested: false,
            head_distance: None,
            whole_distance: None,
            haruka_score: None,
            person_score: None,
            verification: None,
        };
        let hint = |visual| rank(Some(0.95), Some(visual), None).unwrap().hint;
        assert_eq!(hint(v), LocalHint::Agreement);
        assert_eq!(
            hint(Visual {
                margin_crop: 0,
                ..v
            }),
            LocalHint::Name
        );
        assert_eq!(
            hint(Visual {
                contested: true,
                ..v
            }),
            LocalHint::Name
        );
        assert_eq!(rank(None, Some(v), None).unwrap().hint, LocalHint::Similar);
    }

    #[test]
    fn a_weak_head_match_waits_unless_a_name_supports_it() {
        let mut v = Visual { head_distance: Some(0.14), distance: 0.18, ..Visual::default() };
        assert_eq!(priority(0.0, Some(v)), Priority::Deferred);
        v.haruka_score = Some(0.72);
        assert_eq!(priority(0.35, Some(v)), Priority::Supported);
        v.person_score = Some(0.94);
        assert_eq!(priority(0.35, Some(v)), Priority::Person);
    }
}
