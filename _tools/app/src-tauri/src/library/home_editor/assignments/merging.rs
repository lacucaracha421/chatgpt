//! Same-series identity merge. Only an unchanged preview can be committed.
use super::{editing, optional, required};
use crate::library::{
    character_groups::groups_in,
    characters::{Error, Result, Target, MAX_REFERENCES, REFERENCE_COUNT},
    Library,
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};

// Compare the latest decision on each side. Earlier rejections stay in the
// history. A cleared decision must not revive an older confirmation.
const WINNERS: &str = "
WITH current AS (
 SELECT sequence, source_asset_id, asset_id, decision, origin
 FROM character_decisions d WHERE target_id IN (?1,?2)
 AND NOT EXISTS (SELECT 1 FROM character_decisions newer
   WHERE newer.target_id=d.target_id AND newer.source_asset_id=d.source_asset_id
     AND newer.sequence>d.sequence)
), ranked AS (
 SELECT *, max(sequence) OVER (PARTITION BY source_asset_id) AS latest,
 row_number() OVER (PARTITION BY source_asset_id ORDER BY
 CASE WHEN decision='accepted' AND origin='manual' THEN 1
      WHEN decision='rejected' AND origin='manual' THEN 2
      WHEN decision='accepted' THEN 3
      WHEN decision='rejected' THEN 4 ELSE 5 END, sequence DESC) AS priority
 FROM current
)
SELECT sequence,latest,asset_id FROM ranked WHERE priority=1";

fn combine_decisions(db: &Connection, keep: &str, other: &str) -> Result<()> {
    let conflicts = db
        .prepare(WINNERS)?
        .query_map(params![keep, other], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    db.execute(
        "UPDATE character_decisions SET target_id=?1 WHERE target_id=?2",
        params![keep, other],
    )?;
    // Keep sequence numbers and original evidence. Replay a decision only when
    // chronological order across the two identities would change the winner.
    for (winner, latest) in conflicts {
        if winner != latest {
            db.execute(
                "INSERT INTO character_decisions
                (target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,
                 baseline_fingerprint,reference_snapshot,origin,created_at)
                SELECT target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,
                 baseline_fingerprint,reference_snapshot,origin,?2 FROM character_decisions
                WHERE sequence=?1",
                params![winner, chrono::Utc::now().to_rfc3339()],
            )?;
        }
    }
    Ok(())
}

fn reference_union(
    db: &Connection,
    keep: &Target,
    other: &Target,
) -> Result<BTreeMap<String, String>> {
    let mut refs = BTreeMap::new();
    let mut hashes = HashSet::new();
    for t in [keep, other] {
        for r in t.references.iter().chain(&t.learned_references) {
            let Some(id) = r.asset_id.as_ref().filter(|_| r.status == "ready") else {
                return Err(Error::Invalid(
                    "사용할 수 없는 레퍼런스를 먼저 확인하십시오.",
                ));
            };
            if let Some(existing) = refs.get(id) {
                if existing != &r.asset_hash {
                    return Err(Error::Stale);
                }
            } else {
                if !hashes.insert(&r.asset_hash) {
                    return Err(Error::Invalid(
                        "내용이 같은 레퍼런스 중 하나를 먼저 선택하십시오.",
                    ));
                }
                refs.insert(id.clone(), r.asset_hash.clone());
            }
        }
    }
    if refs.len() > MAX_REFERENCES {
        return Err(Error::Invalid("통합할 레퍼런스를 25장 이하로 줄이십시오."));
    }
    let ids = serde_json::to_string(&refs.keys().collect::<Vec<_>>())?;
    let conflict: bool = db.query_row("SELECT
        EXISTS(SELECT 1 FROM character_reference_exclusions WHERE target_id IN (?1,?2)
            AND asset_id IN (SELECT value FROM json_each(?3)))
        OR EXISTS(SELECT 1 FROM character_reference_regions a JOIN character_reference_regions b USING(asset_id)
            WHERE a.target_id=?1 AND b.target_id=?2 AND (a.bounds_json<>b.bounds_json OR
             a.asset_hash<>b.asset_hash OR a.baseline_fingerprint<>b.baseline_fingerprint))",
        params![keep.id,other.id,ids],|r| r.get(0))?;
    if conflict {
        return Err(Error::Invalid(
            "레퍼런스 제외 또는 인물 영역 설정이 다릅니다. 먼저 설정을 맞추십시오.",
        ));
    }
    Ok(refs)
}

fn copy_evidence(
    db: &Connection,
    keep: &Target,
    other: &Target,
    refs: &BTreeMap<String, String>,
) -> Result<()> {
    // Leave existing slots and learned provenance intact. Overflow from the
    // other record is stored alongside the existing extended references.
    let now = chrono::Utc::now().to_rfc3339();
    let mut free = (0..REFERENCE_COUNT)
        .filter(|slot| !keep.references.iter().any(|r| r.slot as usize == *slot));
    for (id, hash) in refs {
        let user: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM character_references
            WHERE asset_id=?3 AND target_id IN (?1,?2)) OR EXISTS(SELECT 1 FROM character_learned_references
            WHERE asset_id=?3 AND target_id IN (?1,?2) AND provenance='user')",
            params![keep.id,other.id,id],|r|r.get(0))?;
        if keep
            .references
            .iter()
            .any(|r| r.asset_id.as_ref() == Some(id))
        {
            continue;
        }
        if user
            && !keep
                .learned_references
                .iter()
                .any(|r| r.asset_id.as_ref() == Some(id))
        {
            if let Some(slot) = free.next() {
                db.execute("INSERT INTO character_references(target_id,slot,asset_id,asset_hash) VALUES(?1,?2,?3,?4)", params![keep.id,slot as i64,id,hash])?;
                continue;
            }
        }
        db.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,created_at,provenance)
            VALUES(?1,?2,?3,?4,?5) ON CONFLICT(target_id,asset_id) DO UPDATE SET provenance=excluded.provenance",
            params![keep.id,id,hash,now,if user {"user"} else {"automatic"}])?;
    }
    let pair = params![keep.id, other.id];
    db.execute(
        "INSERT OR IGNORE INTO character_reference_regions SELECT ?1,asset_id,asset_hash,
        baseline_fingerprint,bounds_json FROM character_reference_regions WHERE target_id=?2",
        pair,
    )?;
    db.execute(
        "INSERT OR IGNORE INTO character_reference_exclusions(target_id,asset_id,created_at)
        SELECT ?1,asset_id,created_at FROM character_reference_exclusions WHERE target_id=?2",
        pair,
    )?;
    db.execute(
        "INSERT OR IGNORE INTO character_target_tagger_tags(target_id,tag)
        SELECT ?1,tag FROM character_target_tagger_tags WHERE target_id=?2",
        pair,
    )?;
    db.execute(
        "INSERT OR IGNORE INTO character_target_tagger_tag_exclusions(target_id,tag,created_at)
        SELECT ?1,tag,created_at FROM character_target_tagger_tag_exclusions WHERE target_id=?2",
        pair,
    )?;
    Ok(())
}

pub(super) fn run(lib: &Library, data: &Value, apply: bool) -> Result<Value> {
    let series = required(data, "seriesId")?;
    let name = required(data, "displayName")?.trim();
    let keep_id = required(data, "keepId")?;
    let other_id = required(data, "otherId")?;
    if keep_id == other_id
        || name.is_empty()
        || !data["groupId"].is_string() && !matches!(data.get("groupId"), Some(Value::Null))
    {
        return Err(Error::Stale);
    }
    let mut db = lib.connection()?;
    let tx = db.transaction_with_behavior(if apply {
        TransactionBehavior::Immediate
    } else {
        TransactionBehavior::Deferred
    })?;
    let keep = lib.read_character_target(&tx, keep_id)?;
    let other = lib.read_character_target(&tx, other_id)?;
    let first = editing::snapshot(&tx, &keep, series)?;
    let second = editing::snapshot(&tx, &other, series)?;
    if other.linked_classification_id.is_some()
        && other.linked_classification_id != keep.linked_classification_id
    {
        return Err(Error::Invalid(
            "연결된 폴더를 유지할 캐릭터로 선택하십시오.",
        ));
    }
    let groups = groups_in(&tx, Some(series))?;
    let group = optional(data, "groupId")
        .map(|id| groups.iter().find(|g| g.id == id).ok_or(Error::Stale))
        .transpose()?;
    let duplicate:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM character_targets
        WHERE series_classification_id=?1 AND display_name=?2 COLLATE NOCASE AND id NOT IN (?3,?4))",
        params![series,name,keep_id,other_id],|r|r.get(0))?;
    if duplicate {
        return Err(Error::Invalid("같은 이름의 다른 캐릭터가 있습니다."));
    }
    let pair = params![keep_id, other_id];
    let pending: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_reference_reinforcement_runs
        WHERE target_id IN (?1,?2) AND state='pending')",
        pair,
        |r| r.get(0),
    )?;
    if pending {
        return Err(Error::Invalid("자동 보강된 레퍼런스를 먼저 확인하십시오."));
    }
    let tags: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_target_tagger_tags t
        JOIN character_target_tagger_tag_exclusions x USING(tag)
        WHERE t.target_id IN (?1,?2) AND x.target_id IN (?1,?2))",
        pair,
        |r| r.get(0),
    )?;
    if tags {
        return Err(Error::Invalid(
            "같은 태그의 등록과 제외 설정을 먼저 확인하십시오.",
        ));
    }
    let refs = reference_union(&tx, &keep, &other)?;
    let sequence: i64 = tx.query_row(
        "SELECT coalesce(max(sequence),0) FROM character_decisions
        WHERE target_id IN (?1,?2)",
        pair,
        |r| r.get(0),
    )?;
    let visible = |side: &Value| -> Result<HashSet<String>> {
        let mut ids: HashSet<String> = serde_json::from_value(side["linked"].clone())?;
        ids.extend(serde_json::from_value::<Vec<String>>(
            side["references"].clone(),
        )?);
        Ok(ids)
    };
    let kept = visible(&first)?;
    let incoming = visible(&second)?.difference(&kept).count();
    let preview = json!({"seriesId":series,"displayName":name,"keep":first,"other":second,
        "group":group.map(|g|(&g.id,&g.name,g.revision)), "sequence":sequence,
        "incomingCount":incoming,"total":kept.len()+incoming,"referenceCount":refs.len(),
        "recognition":keep.enabled && refs.len()>=REFERENCE_COUNT});
    if !apply {
        return Ok(preview);
    }
    if data["preview"] != preview {
        return Err(Error::Stale);
    }
    editing::regroup(
        &tx,
        series,
        other_id,
        optional(&second, "groupId"),
        &Value::Null,
    )?;
    editing::regroup(
        &tx,
        series,
        keep_id,
        optional(&first, "groupId"),
        &json!({"groupId":data["groupId"]}),
    )?;
    copy_evidence(&tx, &keep, &other, &refs)?;
    combine_decisions(&tx, keep_id, other_id)?;
    tx.execute("DELETE FROM character_targets WHERE id=?1", [other_id])?;
    tx.execute(
        "UPDATE character_targets SET display_name=?2,revision=revision+1,updated_at=?3,
        manual_only=CASE WHEN ?4 THEN 0 ELSE manual_only END WHERE id=?1",
        params![
            keep_id,
            name,
            chrono::Utc::now().to_rfc3339(),
            refs.len() >= REFERENCE_COUNT
        ],
    )?;
    if refs.len() >= REFERENCE_COUNT {
        tx.execute(
            "DELETE FROM character_manual_targets WHERE target_id=?1",
            [keep_id],
        )?;
    }
    let target = lib.read_character_target(&tx, keep_id)?;
    if target.usable_references().count() != refs.len() || preview["recognition"] != target.ready {
        return Err(Error::Stale);
    }
    tx.commit()?;
    lib.publication_inputs.signal(&[1]);
    Ok(json!({"target":target,"total":preview["total"]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{
        characters::{tests::Fixture, DecisionKind, DecisionRequest},
        home_editor::MemoEditor,
    };

    #[test]
    fn merge_rechecks_the_preview_and_keeps_manual_evidence_in_the_chosen_group() {
        let f = Fixture::new();
        let e = MemoEditor(f.library.clone());
        let create = |name: &str, refs: Vec<&str>, group: Option<&str>| {
            let mut ids = refs.clone();
            ids.push("asset-5");
            let mut req = json!({"seriesId":f.series,"register":true,"displayName":name,
                "assetIds":ids,"referenceAssetIds":refs,"newGroup":group});
            for row in e.character_action("creation", &req).unwrap()["media"]
                .as_array()
                .unwrap()
            {
                req["expected"][row["id"].as_str().unwrap()] = json!([row["hash"], row["folder"]]);
            }
            e.character_action("compose", &req).unwrap()["target"].clone()
        };
        let keep = create("Existing", vec!["asset-0", "asset-1"], None);
        let old = create(
            "Description",
            vec!["asset-2", "asset-3", "asset-4"],
            Some("Group"),
        );
        let group = f.library.character_groups(&f.series).unwrap().remove(0);
        let mut request = json!({"seriesId":f.series,"keepId":keep["id"],"otherId":old["id"],
            "displayName":"Description","groupId":group.id});
        let preview = run(&f.library, &request, false).unwrap();
        assert_eq!(preview["total"], 6);
        assert_eq!(preview["incomingCount"], 3);
        request["preview"] = preview;
        f.library
            .record_character_decisions(DecisionRequest {
                target_id: old["id"].as_str().unwrap().into(),
                expected_fingerprint: old["fingerprint"].as_str().unwrap().into(),
                asset_ids: vec!["asset-0".into()],
                decision: DecisionKind::Rejected,
                baseline_fingerprint: None,
                scan_id: None,
            })
            .unwrap();
        assert!(matches!(run(&f.library, &request, true), Err(Error::Stale)));
        request["preview"] = run(&f.library, &request, false).unwrap();
        let result = run(&f.library, &request, true).unwrap();
        assert_eq!(result["target"]["ready"], true);
        assert_eq!(result["target"]["displayName"], "Description");
        let id = keep["id"].as_str().unwrap();
        assert_eq!(
            f.library.character_groups(&f.series).unwrap()[0].target_ids,
            vec![id]
        );
        for i in 0..6 {
            assert_eq!(
                f.library
                    .character_relations_for_asset(&format!("asset-{i}"))
                    .unwrap(),
                vec![id]
            );
        }
        let db = f.library.connection().unwrap();
        assert_eq!(db.query_row("SELECT count(*) FROM character_decisions WHERE target_id=?1 AND decision='rejected'",[id],|r|r.get::<_,i64>(0)).unwrap(),1);
    }
}
