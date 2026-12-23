//! In-memory receipt for one same-series move or addition. Never accept a
//! client-supplied history snapshot, undo a file move, or erase a decision.
use super::{decision, optional, required, MemoEditor};
use crate::library::{
    character_autotag, character_extras,
    characters::{CharacterMoveTarget, DecisionKind, Error, Result},
    library_id_on,
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::Value;

pub struct AssignmentUndo {
    library: String,
    series: String,
    ids: String,
    source: Option<String>,
    prior: i64,
    tags: String,
    routing: String,
    references: String,
    portrait: Option<String>,
    after: String,
}

fn maximum(db: &Connection) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(sequence),0) FROM character_decisions",
        [],
        |r| r.get(0),
    )?)
}

// Include the automatic departure from 기타, even when it was not named
// explicitly. An unrelated edit elsewhere in the series does not expire undo.
fn stamp(db: &Connection, ids: &str, prior: i64, source: Option<&str>) -> Result<String> {
    Ok(db.query_row("WITH selected AS (SELECT value AS id FROM json_each(?1)),
        touched AS (SELECT DISTINCT target_id FROM character_decisions
          WHERE sequence>?2 AND source_asset_id IN (SELECT id FROM selected) UNION SELECT ?3)
        SELECT json_array(
          (SELECT json_group_array(json_array(a.id,a.status,a.content_hash,c.classification_id,
              r.assignment_source,r.updated_at,(SELECT max(sequence) FROM character_decisions WHERE source_asset_id=a.id)))
             FROM (SELECT * FROM selected ORDER BY id) s JOIN assets a ON s.id=a.id
             LEFT JOIN asset_classifications c ON a.id=c.asset_id LEFT JOIN asset_routing_state r ON a.id=r.asset_id),
          (SELECT json_group_array(json_array(t.id,t.revision,t.series_classification_id,m.group_id))
             FROM character_targets t LEFT JOIN character_group_members m ON t.id=m.target_id
             WHERE t.id IN (SELECT target_id FROM touched)),
          (SELECT json_group_array(json_array(target_id,asset_id,created_at)) FROM character_tagger_candidates
             WHERE asset_id IN (SELECT id FROM selected) AND target_id IN (SELECT target_id FROM touched))
        )",params![ids,prior,source],|r|r.get(0))?)
}

impl MemoEditor {
    /// The single destination may be an empty (virtual) 기타. Resolve it in
    /// the same transaction, so a stale move cannot leave a partial edit.
    pub fn assign_in_series(&self, data: &Value) -> Result<(String, Option<AssignmentUndo>)> {
        let series = required(data, "seriesId")?;
        let selected: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
        let [row] = data["targets"].as_array().ok_or(Error::Stale)?.as_slice() else {
            return Err(Error::Stale);
        };
        if !(1..=200).contains(&selected.len())
            || selected
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != selected.len()
        {
            return Err(Error::Stale);
        }
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let destination: CharacterMoveTarget = if row["kind"] == "extras"
            && optional(row, "targetId").is_none()
            && optional(row, "id").is_none()
        {
            if required(row, "seriesId")? != series {
                return Err(Error::Stale);
            }
            let id = character_extras::ensure_extras_in(&tx, series, optional(row, "groupId"))?;
            let t = self.0.read_character_target(&tx, &id)?;
            CharacterMoveTarget {
                target_id: id,
                expected_fingerprint: t.fingerprint,
            }
        } else {
            serde_json::from_value(row.clone())?
        };
        let source: Option<CharacterMoveTarget> = serde_json::from_value(data["source"].clone())?;
        let dest = destination.target_id.clone();
        let from = source.as_ref().map(|s| s.target_id.clone());
        for id in std::iter::once(&dest).chain(&from) {
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM character_targets WHERE id=?1 AND series_classification_id=?2)",
                params![id, series],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Error::Stale);
            }
        }
        let prior = maximum(&tx)?;
        let ids = serde_json::to_string(&selected)?;
        let tags=tx.query_row("SELECT json_group_array(json_array(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at))
            FROM character_tagger_candidates WHERE asset_id IN (SELECT value FROM json_each(?1)) AND target_id IN (?2,?3)",
            params![ids,from,dest],|r|r.get(0))?;
        let routing = tx.query_row(
            "SELECT json_group_array(json_array(a.value,r.assignment_source,r.updated_at))
            FROM json_each(?1) a LEFT JOIN asset_routing_state r ON r.asset_id=a.value",
            [&ids],
            |r| r.get(0),
        )?;
        let references: String = tx.query_row(
            "SELECT json_group_array(json_array(a.value,b.slot,coalesce(b.asset_hash,l.asset_hash),
             l.provenance,l.created_at,p.baseline_fingerprint,p.bounds_json,x.created_at))
            FROM json_each(?1) a
            LEFT JOIN character_references b ON b.target_id=?2 AND b.asset_id=a.value
            LEFT JOIN character_learned_references l ON l.target_id=?2 AND l.asset_id=a.value
            LEFT JOIN character_reference_regions p ON p.target_id=?2 AND p.asset_id=a.value
            LEFT JOIN character_reference_exclusions x ON x.target_id=?2 AND x.asset_id=a.value
            WHERE b.slot IS NOT NULL OR l.asset_id IS NOT NULL",
            params![ids, from],
            |r| r.get(0),
        )?;
        let portrait = tx.query_row(
            "SELECT (SELECT thumbnail_asset_id FROM character_targets WHERE id=?1)",
            [&from],
            |r| r.get(0),
        )?;
        if let Some(source) = source {
            self.0.correct_character_placement_in(
                &tx,
                source,
                destination,
                selected,
                data["includeEstimates"] == true,
                data["source"]["referenceRevision"].as_i64(),
            )?;
        } else {
            self.0.write_character_decisions(
                &tx,
                decision(destination, selected, DecisionKind::Accepted),
            )?;
        }
        let undo = if maximum(&tx)? == prior && references == "[]" {
            None
        } else {
            Some(AssignmentUndo {
                library: library_id_on(&tx)?,
                series: series.into(),
                after: stamp(&tx, &ids, prior, from.as_deref())?,
                ids,
                source: from,
                prior,
                tags,
                routing,
                references,
                portrait,
            })
        };
        tx.commit()?;
        self.0.character_changes.series_analysed(Some(series));
        Ok((dest, undo))
    }

    pub fn undo_assignment(&self, undo: AssignmentUndo) -> Result<()> {
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if library_id_on(&tx)? != undo.library
            || stamp(&tx, &undo.ids, undo.prior, undo.source.as_deref())? != undo.after
        {
            return Err(Error::Stale);
        }
        // Replay the previous effective decision for each changed pair. Restore
        // extras last because accepting a person clears the matching bucket.
        let now = chrono::Utc::now().to_rfc3339();
        tx.execute("WITH changes AS (
            SELECT target_id,source_asset_id,max(sequence) AS seq FROM character_decisions
            WHERE sequence>?1 AND source_asset_id IN (SELECT value FROM json_each(?2))
            GROUP BY target_id,source_asset_id)
            INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,
                baseline_fingerprint,reference_snapshot,origin,created_at)
            SELECT d.target_id,d.asset_id,d.source_asset_id,coalesce(p.asset_hash,d.asset_hash),coalesce(p.decision,'cleared'),
                coalesce(p.target_fingerprint,d.target_fingerprint),p.baseline_fingerprint,
                coalesce(p.reference_snapshot,json_object('reason','assignment_undo','learningDisabled',1)),
                coalesce(p.origin,'manual'),?3
            FROM changes c JOIN character_decisions d ON d.sequence=c.seq
            JOIN character_targets t ON t.id=d.target_id
            LEFT JOIN character_decisions p ON p.sequence=(SELECT max(sequence) FROM character_decisions
              WHERE target_id=c.target_id AND source_asset_id=c.source_asset_id AND sequence<=?1)
            ORDER BY t.role",params![undo.prior,undo.ids,now])?;
        if undo.references != "[]" {
            undo.restore_references(&tx, &now)?;
        }
        tx.execute("INSERT OR IGNORE INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at)
            SELECT value->>0,value->>1,value->>2,value->>3,value->>4,value->>5,value->>6 FROM json_each(?1)",[&undo.tags])?;
        tx.execute(
            "DELETE FROM asset_routing_state WHERE asset_id IN
            (SELECT value->>0 FROM json_each(?1) WHERE value->>1 IS NULL)",
            [&undo.routing],
        )?;
        tx.execute("INSERT INTO asset_routing_state(asset_id,assignment_source,updated_at)
            SELECT value->>0,value->>1,value->>2 FROM json_each(?1) WHERE value->>1 IS NOT NULL
            ON CONFLICT(asset_id) DO UPDATE SET assignment_source=excluded.assignment_source,updated_at=excluded.updated_at",[&undo.routing])?;
        for id in serde_json::from_str::<Vec<String>>(&undo.ids)? {
            character_autotag::refresh_character_review_state(&tx, &id)?;
        }
        tx.commit()?;
        self.0
            .character_changes
            .series_analysed(Some(undo.series.as_str()));
        Ok(())
    }
}

impl AssignmentUndo {
    fn restore_references(&self, db: &Connection, now: &str) -> Result<()> {
        let pair = params![self.source, self.references];
        db.execute(
            "INSERT INTO character_references(target_id,asset_id,slot,asset_hash)
            SELECT ?1,value->>0,value->>1,value->>2 FROM json_each(?2) WHERE value->>1 IS NOT NULL",
            pair,
        )?;
        db.execute("INSERT INTO character_learned_references(target_id,asset_id,asset_hash,provenance,created_at)
            SELECT ?1,value->>0,value->>2,value->>3,value->>4 FROM json_each(?2) WHERE value->>3 IS NOT NULL",pair)?;
        db.execute("INSERT INTO character_reference_regions(target_id,asset_id,asset_hash,baseline_fingerprint,bounds_json)
            SELECT ?1,value->>0,value->>2,value->>5,value->>6 FROM json_each(?2) WHERE value->>5 IS NOT NULL",pair)?;
        db.execute(
            "DELETE FROM character_reference_exclusions WHERE target_id=?1 AND asset_id IN
            (SELECT value->>0 FROM json_each(?2) WHERE value->>7 IS NULL)",
            pair,
        )?;
        db.execute("UPDATE character_targets SET thumbnail_asset_id=?2,revision=revision+1,updated_at=?3 WHERE id=?1",params![self.source,self.portrait,now])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;
    use serde_json::json;

    #[test]
    fn undo_restores_source_references_and_preserves_later_corrections() {
        let f = Fixture::new();
        let e = MemoEditor(f.library.clone());
        let ids = json!(["asset-0", "asset-1", "asset-2", "asset-3", "asset-4", "asset-5"]);
        let mut req = json!({"seriesId":f.series,"register":true,"displayName":"Source","assetIds":ids,
            "referenceAssetIds":ids,"thumbnailAssetId":"asset-0"});
        for row in e.character_action("creation", &req).unwrap()["media"]
            .as_array()
            .unwrap()
        {
            req["expected"][row["id"].as_str().unwrap()] = json!([row["hash"], row["folder"]]);
        }
        let t = e.character_action("compose", &req).unwrap()["target"].clone();
        let id = t["id"].as_str().unwrap();
        let batch = || {
            let now = f.library.get_character_target(id).unwrap();
            json!({"seriesId":f.series,"assetIds":["asset-0","asset-5"],
                "source":{"targetId":id,"expectedFingerprint":now.fingerprint,"referenceRevision":now.revision},
                "targets":[{"kind":"extras","seriesId":f.series}]})
        };
        let (extra, undo) = e.assign_in_series(&batch()).unwrap();
        assert_eq!(
            f.library.character_relations_for_asset("asset-0").unwrap(),
            vec![extra.as_str()]
        );
        e.undo_assignment(undo.unwrap()).unwrap();
        let restored = f.library.get_character_target(id).unwrap();
        assert_eq!(restored.thumbnail_asset_id.as_deref(), Some("asset-0"));
        assert_eq!(restored.usable_references().count(), 6);
        for asset in ["asset-0", "asset-5"] {
            assert_eq!(
                f.library.character_relations_for_asset(asset).unwrap(),
                vec![id]
            );
        }
        let (_, pending) = e.assign_in_series(&batch()).unwrap();
        let now = f.library.get_character_target(id).unwrap();
        let add = json!({"seriesId":f.series,"assetIds":["asset-0"],"targets":[{"targetId":id,"expectedFingerprint":now.fingerprint}]});
        let (_, addition) = e.assign_in_series(&add).unwrap();
        assert!(matches!(
            e.undo_assignment(pending.unwrap()),
            Err(Error::Stale)
        ));
        assert_eq!(
            f.library.character_relations_for_asset("asset-0").unwrap(),
            vec![id]
        );
        e.undo_assignment(addition.unwrap()).unwrap();
        assert_eq!(
            f.library.character_relations_for_asset("asset-0").unwrap(),
            vec![extra]
        );
    }
}
