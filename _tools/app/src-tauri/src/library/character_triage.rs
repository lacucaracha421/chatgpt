//! Per-series projection. A suggestion never enters a relation or a training set.
use super::{
    characters::{DecisionKind, DecisionRequest, Error, Result},
    home_editor::MemoEditor,
};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub asset: String,
    pub hash: String,
    pub state: String,
    pub target: String,
    pub name: String,
    pub can_clear: bool,
    pub count: i32,
    pub estimates: Vec<(String, String)>,
}

impl Placement {
    /// Focus one pending person without changing the asset's confirmed state.
    pub fn focus_estimate(&mut self, target: Option<&str>) {
        let Some((id, name)) = self
            .estimates
            .iter()
            .find(|(id, _)| target.is_none_or(|t| id == t))
        else {
            return;
        };
        self.state = "estimated".into();
        self.target.clone_from(id);
        self.name.clone_from(name);
        self.count = 0;
        self.can_clear = false;
    }
}

/// Load the shared estimate rows before the first series or inspector needs
/// them. A cold score cache takes seconds to read from disk.
pub fn warm(root: &Path) {
    super::character_shadow_review::warm_predictions(root);
}

pub fn placements(
    db: &Connection,
    root: &Path,
    series: &str,
    asset: Option<&str>,
) -> rusqlite::Result<Vec<Placement>> {
    let mut sql = include_str!("character_triage.sql").replace(
        "/* crossover */",
        include_str!("character_crossover_pending.sql"),
    );
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='character_background')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        sql = sql.replace(
            "LEFT JOIN character_background b",
            "LEFT JOIN (SELECT NULL series_id,NULL asset_id WHERE 0) b",
        );
    }
    let guesses = super::character_shadow_review::series_predictions(root, db, series, asset)
        .unwrap_or_else(|_| "[]".into());
    let provisional = super::character_shadow::provisional::predictions(root, db, series, asset)
        .unwrap_or_else(|_| "[]".into());
    let mut stmt = db.prepare(&sql)?;
    let rows = stmt.query_map(params![series, guesses, asset, provisional], |r| {
        Ok(Placement {
            asset: r.get(0)?,
            hash: r.get(1)?,
            state: r.get(2)?,
            target: r.get(3)?,
            name: r.get(4)?,
            can_clear: r.get(5)?,
            count: r.get(6)?,
            estimates: r
                .get::<_, Option<String>>(7)?
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        7,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?
                .unwrap_or_default(),
        })
    })?;
    rows.collect()
}

type Tag = (String, Option<f64>, Option<f64>, String);
pub struct Undo {
    series: String,
    before: Placement,
    after: Placement,
    sequence: i64,
    prior: Vec<i64>,
    tag: Option<Tag>,
}

fn sequence(db: &Connection, asset: &str) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT coalesce(max(sequence),0) FROM character_decisions WHERE source_asset_id=?1",
        [asset],
        |r| r.get(0),
    )
}

fn background(db: &Connection, series: &str, asset: &str, add: bool) -> Result<()> {
    if add {
        super::character_hub::candidate_media_mode(db, series, asset, false, true)?;
        db.execute("INSERT INTO character_series_asset_exclusions(series_id,asset_id,created_at) VALUES(?1,?2,?3)",params![series,asset,chrono::Utc::now().to_rfc3339()])?;
        db.execute(
            "INSERT INTO character_background(series_id,asset_id) VALUES(?1,?2)",
            params![series, asset],
        )?;
    } else {
        if db.execute("DELETE FROM character_series_asset_exclusions WHERE series_id=?1 AND asset_id=?2 AND EXISTS(SELECT 1 FROM character_background WHERE series_id=?1 AND asset_id=?2)",params![series,asset])?!=1{return Err(Error::Stale)}
    }
    Ok(())
}

impl MemoEditor {
    fn placement(&self, db: &Connection, series: &str, id: &str) -> Result<Placement> {
        placements(db, self.0.root(), series, Some(id))?
            .pop()
            .ok_or(Error::Stale)
    }
    pub fn classify_photo(
        &self,
        series: &str,
        id: &str,
        state: &str,
        target: &str,
        hash: &str,
        op: &str,
    ) -> Result<Undo> {
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut before = self.placement(&tx, series, id)?;
        if state == "estimated" {
            before.focus_estimate(Some(target));
        }
        if before.state != state || before.target != target || before.hash != hash {
            return Err(Error::Stale);
        }
        let mut prior = vec![];
        let mut tag = None;
        match (state, op) {
            ("unclassified", "extra") => background(&tx, series, id, true)?,
            ("extras", "clear") => background(&tx, series, id, false)?,
            _ => {
                let decision = match (state, op) {
                    ("estimated", "accept") => DecisionKind::AcceptedMembershipOnly,
                    ("estimated", "reject") => DecisionKind::Rejected,
                    ("confirmed", "clear") if before.can_clear => DecisionKind::Cleared,
                    _ => return Err(Error::Stale),
                };
                // A named assignment may displace work-only or group-only memberships.
                prior=tx.prepare("SELECT r.sequence FROM character_relations r JOIN character_targets t ON t.id=r.target_id WHERE r.asset_id=?1 AND t.series_classification_id=?2")?
 .query_map(params![id,series],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?;
                tag=tx.query_row("SELECT reason,pixai_score,canary_score,created_at FROM character_tagger_candidates WHERE asset_id=?1 AND target_id=?2",params![id,target],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
                let t = self.0.read_character_target(&tx, target)?;
                self.0.write_character_decisions(
                    &tx,
                    DecisionRequest {
                        target_id: t.id,
                        expected_fingerprint: t.fingerprint,
                        asset_ids: vec![id.into()],
                        decision,
                        baseline_fingerprint: None,
                        scan_id: None,
                    },
                )?;
            }
        }
        let after = self.placement(&tx, series, id)?;
        let sequence = sequence(&tx, id)?;
        tx.commit()?;
        self.0.character_changes.series_analysed(Some(series));
        Ok(Undo {
            series: series.into(),
            before,
            after,
            sequence,
            prior,
            tag,
        })
    }

    pub fn undo_classification(&self, undo: Undo) -> Result<()> {
        let mut db = self.0.connection()?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let b = undo.before;
        let series = &undo.series;
        let id = &b.asset;
        if sequence(&tx, id)? != undo.sequence || self.placement(&tx, series, id)? != undo.after {
            return Err(Error::Stale);
        }
        if b.state == "extras" || undo.after.state == "extras" {
            background(&tx, series, id, b.state == "extras")?;
        } else {
            // Append compensating events. Never delete decisions or replace later edits.
            let now = chrono::Utc::now().to_rfc3339();
            if b.state == "estimated" {
                let t = self.0.read_character_target(&tx, &b.target)?;
                tx.execute("INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,created_at)
 VALUES(?1,?2,?2,?3,'cleared',?4,json_object('reason','triage_undo','learningDisabled',1),?5)",params![b.target,id,b.hash,t.fingerprint,now])?;
                if let Some((reason, pixai, canary, created)) = undo.tag {
                    tx.execute("INSERT OR IGNORE INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",params![b.target,id,b.hash,reason,pixai,canary,created])?;
                }
            }
            for seq in undo.prior {
                tx.execute("INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,created_at)
 SELECT target_id,asset_id,source_asset_id,asset_hash,decision,target_fingerprint,reference_snapshot,origin,?2 FROM character_decisions d WHERE sequence=?1
 AND NOT EXISTS(SELECT 1 FROM character_relations r WHERE r.target_id=d.target_id AND r.asset_id=d.asset_id)",params![seq,now])?;
            }
        }
        tx.commit()?;
        self.0
            .character_changes
            .series_analysed(Some(series.as_str()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;
    #[test]
    fn character_triage_correct_current_estimate() {
        use crate::library::characters::CharacterMoveTarget;
        let f = Fixture::new();
        let source = f.target("A");
        let destination = f.ready_in_series("B", &f.series);
        let db = f.library.connection().unwrap();
        let id = "asset-5";
        db.execute("INSERT INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at) SELECT ?1,id,content_hash,'recommendation',0.9,0.9,'now' FROM assets WHERE id=?2", params![source.id,id]).unwrap();
        drop(db);
        let move_to = |ids| f.library.correct_character_placement(
            CharacterMoveTarget {target_id:source.id.clone(),expected_fingerprint:source.fingerprint.clone()},
            CharacterMoveTarget {target_id:destination.id.clone(),expected_fingerprint:destination.fingerprint.clone()},
            ids, true);
        assert!(move_to(vec![id.into(), "asset-6".into()]).is_err());
        assert_eq!(move_to(vec![id.into()]).unwrap(), 1);
        let current = MemoEditor(f.library.clone()).placement(&f.library.connection().unwrap(), &f.series, id).unwrap();
        assert_eq!(current.target, destination.id);
        assert!(current.estimates.iter().all(|(k,_)|k != &source.id));
    }

    #[test]
    fn character_triage_estimate_confirm_undo_and_extra() {
        let f = Fixture::new();
        let t = f.target("A");
        let editor = MemoEditor(f.library.clone());
        let db = f.library.connection().unwrap();
        let id = "asset-5";
        let read = || {
            editor
                .placement(&f.library.connection().unwrap(), &f.series, id)
                .unwrap()
        };
        db.execute("INSERT INTO character_tagger_candidates(target_id,asset_id,asset_hash,reason,pixai_score,canary_score,created_at) SELECT ?1,id,content_hash,'recommendation',0.9,0.9,'now' FROM assets WHERE id=?2",params![t.id,id]).unwrap();
        drop(db);
        let guess = read();
        assert_eq!(guess.state, "estimated");
        let decide = |op| editor.classify_photo(&f.series, id, "estimated", &t.id, &guess.hash, op);
        let token = decide("accept").unwrap();
        assert_eq!(read().state, "confirmed");
        assert!(decide("reject").is_err());
        editor.undo_classification(token).unwrap();
        assert_eq!(read(), guess);
        decide("reject").unwrap();
        assert_eq!(read().state, "unclassified");
        let back = editor
            .classify_photo(&f.series, id, "unclassified", "", &guess.hash, "extra")
            .unwrap();
        assert_eq!(read().state, "extras");
        editor.undo_classification(back).unwrap();
        assert_eq!(read().state, "unclassified");
    }
}
