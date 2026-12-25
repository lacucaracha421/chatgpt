//! In-memory receipt for one move, addition or removal, including the folder of
//! images that came from outside the series. Never accept a client-supplied
//! history snapshot, or erase a decision.
use super::{decision, optional, remove_in, required, MemoEditor};
use crate::library::{
    character_autotag, character_extras, character_hub,
    characters::{CharacterMoveTarget, DecisionKind, Error, Result},
    library_id_on,
    models::SetAssetClassification,
    Library,
};
use rusqlite::{params, Connection, TransactionBehavior};
use serde_json::Value;

pub struct AssignmentUndo {
    library: String,
    series: Vec<String>,
    before: Before,
    after: String,
}

/// What an edit may replace, read before it in the same transaction.
struct Before {
    ids: String,
    source: Option<String>,
    prior: i64,
    tags: String,
    routing: String,
    references: String,
    portrait: Option<String>,
    folders: Vec<(String, Option<String>)>,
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

fn folders(db: &Connection, ids: &str) -> Result<Vec<(String, Option<String>)>> {
    Ok(db
        .prepare(
            "SELECT a.value,c.classification_id FROM json_each(?1) a
             LEFT JOIN asset_classifications c ON c.asset_id=a.value ORDER BY a.key",
        )?
        .query_map([ids], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

fn series_of(db: &Connection, target: &str) -> Result<String> {
    use rusqlite::OptionalExtension;
    db.query_row(
        "SELECT series_classification_id FROM character_targets WHERE id=?1",
        [target],
        |r| r.get::<_, Option<String>>(0),
    )
    .optional()?
    .flatten()
    .ok_or(Error::Stale)
}

impl Before {
    fn read(
        tx: &Connection,
        selected: &[String],
        from: Option<&str>,
        dest: Option<&str>,
    ) -> Result<Self> {
        let ids = serde_json::to_string(selected)?;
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
            [from],
            |r| r.get(0),
        )?;
        Ok(Self {
            prior: maximum(tx)?,
            folders: folders(tx, &ids)?,
            ids,
            source: from.map(str::to_owned),
            tags,
            routing,
            references,
            portrait,
        })
    }

    /// Nothing changed when the person had already made the same decisions.
    fn receipt(mut self, tx: &Connection, series: Vec<String>) -> Result<Option<AssignmentUndo>> {
        let now = folders(tx, &self.ids)?;
        self.folders.retain(|row| !now.contains(row));
        if maximum(tx)? == self.prior && self.references == "[]" && self.folders.is_empty() {
            return Ok(None);
        }
        Ok(Some(AssignmentUndo {
            library: library_id_on(tx)?,
            series,
            after: stamp(tx, &self.ids, self.prior, self.source.as_deref())?,
            before: self,
        }))
    }
}

impl MemoEditor {
    /// Put images dropped on a group in its 기타, to be named later. An image
    /// of one of its characters is already there. Returns how many were added.
    pub fn drop_into_group(&self, series: &str, group: &str, ids: &[String]) -> Result<usize> {
        let new = {
            let db = self.0.connection()?;
            let mut here = db.prepare(
                "SELECT EXISTS(SELECT 1 FROM character_relations r
                   JOIN character_group_members m ON m.target_id=r.target_id
                   WHERE m.group_id=?1 AND r.asset_id=?2)",
            )?;
            let mut new = Vec::new();
            for id in ids {
                if !here.query_row([group, id.as_str()], |r| r.get::<_, bool>(0))? {
                    new.push(id);
                }
            }
            if new.is_empty() {
                return Ok(0);
            }
            if new.len() > 200 {
                return Err(Error::Invalid(
                    "그룹에는 한 번에 200장까지 넣을 수 있습니다.",
                ));
            }
            serde_json::json!(new)
        };
        let added = new.as_array().map_or(0, Vec::len);
        let extras = self
            .0
            .character_groups(series)?
            .into_iter()
            .find(|g| g.id == group)
            .ok_or(Error::Stale)?
            .extras_target_id;
        let target = match extras {
            Some(id) => {
                let t = self.0.get_character_target(&id)?;
                serde_json::json!({"targetId":id,"expectedFingerprint":t.fingerprint})
            }
            None => serde_json::json!({"kind":"extras","seriesId":series,"groupId":group}),
        };
        self.assign_in_series(&serde_json::json!({"seriesId":series,"assetIds":new,
            "source":null,"targets":[target],"follow":true}))?;
        Ok(added)
    }

    /// Images already in the destination series keep their folder. With `follow`,
    /// images from elsewhere move into it. The single destination may be an empty (virtual) 기타. Resolve it in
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
        if series_of(&tx, &dest)? != series {
            return Err(Error::Stale);
        }
        let mut touched = vec![series.to_owned()];
        if let Some(source) = &source {
            let owner = series_of(&tx, &source.target_id)?;
            if owner != series {
                touched.push(owner);
            }
        }
        let before = Before::read(
            &tx,
            &selected,
            source.as_ref().map(|s| s.target_id.as_str()),
            Some(&dest),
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
            let (inside, outside): (Vec<_>, Vec<_>) = selected.into_iter().partition(|id| {
                data["follow"] != true
                    || character_hub::candidate_media_mode(&tx, series, id, false, true).is_ok()
            });
            if !outside.is_empty() {
                self.0.move_assets_to_characters_in(
                    &tx,
                    vec![destination.clone()],
                    outside,
                    DecisionKind::Accepted,
                    false,
                )?;
            }
            if !inside.is_empty() {
                self.0.write_character_decisions(
                    &tx,
                    decision(destination, inside, DecisionKind::Accepted),
                )?;
            }
        }
        let undo = before.receipt(&tx, touched.clone())?;
        tx.commit()?;
        self.0
            .character_changes
            .series_analysed(touched.iter().map(String::as_str));
        Ok((dest, undo))
    }

    /// Take images out of one character and nothing else.
    pub fn unlink_character(&self, data: &Value) -> Result<Option<AssignmentUndo>> {
        let selected: Vec<String> = serde_json::from_value(data["assetIds"].clone())?;
        let source = required(data, "targetId")?;
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let series = series_of(&tx, source)?;
        let before = Before::read(&tx, &selected, Some(source), None)?;
        remove_in(&self.0, &tx, data)?;
        let undo = before.receipt(&tx, vec![series.clone()])?;
        tx.commit()?;
        self.0
            .character_changes
            .series_analysed(Some(series.as_str()));
        Ok(undo)
    }

    pub fn undo_assignment(&self, receipt: AssignmentUndo) -> Result<()> {
        let undo = &receipt.before;
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if library_id_on(&tx)? != receipt.library
            || stamp(&tx, &undo.ids, undo.prior, undo.source.as_deref())? != receipt.after
        {
            return Err(Error::Stale);
        }
        for (id, folder) in &undo.folders {
            Library::set_asset_classification_in(
                &tx,
                &SetAssetClassification {
                    asset_ids: vec![id.clone()],
                    classification_id: folder.clone(),
                },
            )?;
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
            .series_analysed(receipt.series.iter().map(String::as_str));
        Ok(())
    }
}

impl Before {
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

    #[test]
    fn undo_returns_images_from_another_series_to_their_folder_and_character() {
        let f = Fixture::new();
        let e = MemoEditor(f.library.clone());
        let create = |series: &str, name: &str, asset: &str| {
            e.character_action(
                "create",
                &json!({"seriesId":series,"displayName":name,"assetIds":[asset]}),
            )
            .unwrap()
        };
        let here = create(&f.series, "Here", "asset-0");
        let there = create(&f.outside, "There", "asset-6");
        let pair = |t: &Value| json!({"targetId":t["id"],"expectedFingerprint":t["fingerprint"]});
        let place = || {
            let folder = f.library.get_asset_classifications("asset-6").unwrap();
            (
                folder.into_iter().map(|c| c.id).collect::<Vec<_>>(),
                f.library.character_relations_for_asset("asset-6").unwrap(),
            )
        };
        let original = place();
        assert_eq!(original.0, vec![f.outside.clone()]);
        for source in [Value::Null, pair(&there)] {
            let (_, undo) = e
                .assign_in_series(&json!({"seriesId":f.series,"assetIds":["asset-6"],
                    "source":source,"targets":[pair(&here)],"follow":true}))
                .unwrap();
            let moved = place();
            assert_eq!(moved.0, vec![f.series.clone()]);
            assert!(moved.1.iter().any(|id| here["id"] == id.as_str()));
            e.undo_assignment(undo.unwrap()).unwrap();
            assert_eq!(place(), original);
        }

        let mut request = pair(&there);
        request["assetIds"] = json!(["asset-6"]);
        let undo = e.unlink_character(&request).unwrap();
        assert_eq!(place(), (vec![f.outside.clone()], vec![]));
        e.undo_assignment(undo.unwrap()).unwrap();
        assert_eq!(place(), original);
    }
}
