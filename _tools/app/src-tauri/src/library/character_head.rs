//! Additional import-only placements. Re-evaluate the same evidence when PixAI
//! arrives later. Historical scores and the review seed never opt in.
use super::Pending;
use crate::library::{
    characters::{Result, Target},
    identity_hint, Library,
};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    tag: String,
    score: f64,
    work: String,
    work_score: f64,
    work_tags: Vec<String>,
    distinct: bool,
    generic: bool,
    distance: f64,
    gap: f64,
    support: usize,
    bounds: [u32; 4],
    series: String,
    revision: i64,
}

// A translated name is only a fallback. Homonyms are not aliases.
fn korean_tag(name: &str) -> Option<&'static str> {
    static INDEX: OnceLock<HashMap<String, Option<String>>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            #[derive(Deserialize)]
            struct Vocabulary {
                names: HashMap<String, String>,
            }
            let data: Vocabulary =
                serde_json::from_str(include_str!("../../../src/characters/modelNamesKo.json"))
                    .expect("bundled character names");
            let mut map = HashMap::new();
            for (tag, name) in data.names {
                map.entry(name)
                    .and_modify(|value| *value = None)
                    .or_insert(Some(tag));
            }
            map
        })
        .get(name)?
        .as_deref()
}

fn agrees(
    c: &Connection,
    asset: &str,
    target: &Target,
    m: &Match,
    px: &identity_hint::Sample,
) -> Result<Option<&'static str>> {
    if target.revision != m.revision
        || target.series_classification_id.as_ref() != Some(&m.series)
        || !(0.85..=1.).contains(&m.score)
        || !(0.0..=0.16).contains(&m.distance)
        || !(0.02..=1.).contains(&m.gap)
        || m.support < 3
        || !(0.0..=1.).contains(&m.work_score)
        || !m.work_tags.contains(&m.work)
    {
        return Ok(None);
    }
    let [x, y, right, bottom] = m.bounds;
    if right.saturating_sub(x) < 36 || bottom.saturating_sub(y) < 36 {
        return Ok(None);
    }
    let (linked,other,has_names,unique,strong,hidden):(bool,bool,bool,bool,bool,bool)=c.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_target_tagger_tags WHERE target_id=?1 AND tag=?2),
                EXISTS(SELECT 1 FROM character_target_tagger_tags WHERE target_id<>?1 AND tag=?2),
                EXISTS(SELECT 1 FROM character_target_tagger_tags WHERE target_id=?1),
                NOT EXISTS(SELECT 1 FROM character_targets WHERE id<>?1 AND display_name=?3 AND role='character'),
                EXISTS(SELECT 1 FROM character_target_tagger_tags m JOIN asset_tagger_character_scores s ON s.tag=m.tag
                  JOIN asset_tagger_coverage a ON a.asset_id=s.asset_id AND a.source=s.source
                  WHERE m.target_id=?1 AND s.asset_id=?4 AND s.source='pixai' AND s.score>=0.85),
                EXISTS(SELECT 1 FROM character_suggestion_ignored_tags WHERE tag=?2)
                OR EXISTS(SELECT 1 FROM asset_auto_tag_edits WHERE asset_id=?4 AND tag IN (?2,?5) AND state='removed')",
        params![target.id,m.tag,target.display_name,asset,m.work],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?)))?;
    if hidden
        || other
        || (!linked
            && (has_names || !unique || korean_tag(&target.display_name) != Some(m.tag.as_str())))
    {
        return Ok(None);
    }
    let works = &px.pixai["copyright"];
    // A crossover may have a second strong work even when both names match.
    // Compare the strongest work on each side before rejecting name agreement.
    let best = |matching: bool| {
        works
            .iter()
            .filter(|(tag, _)| m.work_tags.contains(tag) == matching)
            .map(|(_, score)| *score)
            .fold(0.0, f64::max)
    };
    let (same, other_work) = (best(true), best(false));
    if works.get("original").is_some_and(|p| *p >= 0.85)
        || (other_work > same && other_work >= 0.85 && !m.generic && m.work_score >= 0.85)
    {
        return Ok(None);
    }
    if strong {
        return Ok(Some("character"));
    }
    let characters = &px.pixai["character"];
    let different = characters.iter().any(|(tag, p)| {
        *p >= 0.5 && tag != &m.tag && (*p >= 0.85 || *p >= *characters.get(&m.tag).unwrap_or(&0.))
    });
    Ok((same >= 0.5
        && same > other_work
        && other_work < 0.85
        && !different
        && !m.generic
        && m.distinct
        && m.work_score >= 0.5)
        .then_some("work"))
}

fn publish(
    library: &Library,
    c: &Connection,
    asset: &str,
    hash: &str,
    id: &str,
    version: &str,
    matches: &Value,
) -> Result<usize> {
    let Some(candidates) = matches.as_array().filter(|v| !v.is_empty() && v.len() <= 8) else {
        return Ok(0);
    };
    let open:bool=c.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_autotag_jobs j JOIN assets a ON a.id=j.asset_id
          WHERE j.asset_id=?1 AND j.content_hash=?2 AND a.content_hash=?2 AND j.state='completed'
            AND j.cause='ingestion' AND j.generation=1
            AND NOT EXISTS(SELECT 1 FROM character_decisions WHERE source_asset_id=?1 AND target_id=?3)
            AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=?1 AND target_id=?3)
            AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=?1 AND target_id=?3)
            AND NOT EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=?1 AND target_id=?3 AND reason='veto')
            AND NOT EXISTS(SELECT 1 FROM character_tagger_candidates WHERE asset_id=?1 AND target_id=?3 AND reason='veto')
            AND NOT EXISTS(SELECT 1 FROM character_review_completions r WHERE r.asset_id=?1 AND r.generation=j.generation))",
        params![asset,hash,id],|r|r.get(0))?;
    if !open || crate::library::character_active::managed(c, asset)? {
        return Ok(0);
    }
    let Some(target) = library
        .character_autotag_targets(c, asset)?
        .into_iter()
        .find(|t| t.id == id)
    else {
        return Ok(0);
    };
    let Some(px) = identity_hint::sample(c, asset)? else {
        return Ok(0);
    };
    for raw in candidates {
        let Ok(m) = serde_json::from_value::<Match>(raw.clone()) else {
            continue;
        };
        let Some(signal) = agrees(c, asset, &target, &m, &px)? else {
            continue;
        };
        let snapshot = json!({"scanId":null,"prediction":{"engine":"s36","policyVersion":version,
            "automaticScope":true,"headAgreement":signal,"headBox":m.bounds,"headDistance":m.distance,
            "harukaTag":m.tag,"harukaScore":m.score,"work":m.work},
            "references":target.usable_references().collect::<Vec<_>>()});
        library.accept_s36_in(c, &target, asset, hash, &snapshot)?;
        return Ok(1);
    }
    Ok(0)
}

pub(super) fn publish_live(
    library: &Library,
    c: &Connection,
    p: &Pending,
    response: &Value,
    version: &str,
) -> Result<usize> {
    let mut count = 0;
    for id in p.outcomes.keys() {
        count += publish(
            library,
            c,
            &p.asset_id,
            &p.content_hash,
            id,
            version,
            &response["localVisual"][id]["headMatches"],
        )?;
    }
    Ok(count)
}

pub(in crate::library) fn publish_late(
    library: &Library,
    c: &Connection,
    cache: &Connection,
    version: &str,
) -> Result<usize> {
    if !super::cache_has_origin(cache)? || !cache.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='local_visual_v1')",
        [], |r|r.get::<_,bool>(0))? {return Ok(0)}
    let mut stmt=cache.prepare(
        "SELECT v.asset_id,v.content_hash,v.target_id,v.evidence
         FROM local_visual_v1 v JOIN scores s USING(asset_id,content_hash,target_id,policy_version,scored_at)
         WHERE v.policy_version=?1 AND instr(v.evidence,'\"headMatches\"')>0
           AND s.origin='live' AND s.prior_manual_rejections>=100")?;
    let mut rows = stmt.query([version])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let Ok(evidence) = serde_json::from_str::<Value>(&row.get::<_, String>(3)?) else {
            continue;
        };
        count += publish(
            library,
            c,
            &row.get::<_, String>(0)?,
            &row.get::<_, String>(1)?,
            &row.get::<_, String>(2)?,
            version,
            &evidence["headMatches"],
        )?;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{characters::tests::Fixture, tagger_review};

    #[test]
    fn head_import_recognizes_an_unlinked_korean_name_only_with_work_support() {
        let f = Fixture::new();
        let target = f.ready("루부스카");
        let c = f.library.connection().unwrap();
        let mut sample = identity_hint::sample(&c, "asset-5").unwrap().unwrap();
        let proposal: Match = serde_json::from_value(json!({
            "tag":"rubuska","score":0.99,"work":"reverse:1999","workScore":0.98,
            "workTags":["reverse:1999"],"generic":false,"distinct":true,"distance":0.13,
            "gap":0.05,"support":4,"bounds":[1,1,60,60],
            "series":f.series,"revision":target.revision
        }))
        .unwrap();
        assert_eq!(
            agrees(&c, "asset-5", &target, &proposal, &sample).unwrap(),
            None
        );
        sample
            .pixai
            .get_mut("copyright")
            .unwrap()
            .insert("reverse:1999".into(), 0.9);
        assert_eq!(
            agrees(&c, "asset-5", &target, &proposal, &sample).unwrap(),
            Some("work")
        );
    }

    #[test]
    fn head_import_keeps_crossover_with_matching_name_and_leading_work() {
        let f = Fixture::new();
        let target = f.ready("Alice");
        tagger_review::tests::signals(&f, &target, 0.98, 0.0);
        let c = f.library.connection().unwrap();
        let mut sample = identity_hint::sample(&c, "asset-5").unwrap().unwrap();
        let proposal: Match = serde_json::from_value(json!({
            "tag":"alice","score":0.99,"work":"story","workScore":0.98,
            "workTags":["story"],"generic":false,"distinct":true,"distance":0.1,
            "gap":0.05,"support":4,"bounds":[1,1,60,60],
            "series":f.series,"revision":target.revision
        }))
        .unwrap();
        let works = sample.pixai.get_mut("copyright").unwrap();
        works.insert("story".into(), 1.);
        works.insert("crossover".into(), 0.96);
        assert_eq!(
            agrees(&c, "asset-5", &target, &proposal, &sample).unwrap(),
            Some("character")
        );
        sample.pixai.get_mut("copyright").unwrap().remove("story");
        assert_eq!(
            agrees(&c, "asset-5", &target, &proposal, &sample).unwrap(),
            None
        );
    }
}
