//! Local, user-initiated batches. Python only proposes. Every write rechecks the live
//! library under the editor transaction, including the exact receipt for an undo.
use super::MemoEditor;
use crate::library::{
    artists, character_scope as scope,
    characters::{DecisionKind, DecisionRequest, Error, Result},
    machine_settings,
    models::SetAssetClassification,
    Library,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    python: Option<PathBuf>,
    receipts: Vec<Row>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct Row {
    asset: String,
    hash: String,
    target: String,
    score: f64,
    previous: Option<String>,
    example: Option<String>,
    fingerprint: String,
    scan: String,
    name: String,
    kind: String,
    stamp: String,
    sequence: i64,
}

impl Row {
    fn bulk(&self) -> bool {
        self.kind == "character" || (self.kind == "folder" && self.score >= 0.95)
    }

    fn normal(&self, db: &Connection) -> Result<bool> {
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM assets WHERE id=?1 AND content_hash=?2
            AND status='normal' AND media_kind='image' AND import_source IS NOT 'favorite_cover')",
            params![self.asset, self.hash],
            |r| r.get(0),
        )?)
    }

    fn eligible(&mut self, lib: &Library, db: &Connection) -> Result<bool> {
        if !self.normal(db)? || !(0.5..=1.0).contains(&self.score) {
            return Ok(false);
        }
        if self.kind == "artist" {
            let name: Option<String> = db
                .query_row(
                    "SELECT coalesce(ar.display_name,a.creator_handle,a.creator_url,s.scope_ref)
                 FROM asset_artist_scope s JOIN assets a ON a.id=s.asset_id
                 LEFT JOIN artists ar ON 'artist:'||ar.id=s.scope_ref
                 WHERE s.asset_id=?1 AND s.scope_ref=?2 AND a.status='normal'
                   AND a.import_source IS NOT 'favorite_cover'
                   AND coalesce(ar.hidden,0)=0 AND coalesce(ar.reposter,0)=0
                   AND EXISTS(SELECT 1 FROM asset_artist_scope WHERE asset_id=?3
                       AND scope_ref IN ('unknown:none','unknown:source') AND scope_ref=?4)
                   AND NOT EXISTS(SELECT 1 FROM artist_style_dismissals d
                       LEFT JOIN artist_members m ON m.creator_key=d.artist_id
                       WHERE d.asset_id=?3 AND coalesce('artist:'||m.artist_id,d.artist_id)=?2)",
                    params![self.example, self.target, self.asset, self.previous],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(name) = name else { return Ok(false) };
            self.name = name;
            return Ok(self.score >= 0.75);
        }
        if scope::is_user_corrected(db, &self.asset)? || protected(db, &self.asset)? {
            return Ok(false);
        }
        let Some(allowed) = scope::resolve_character_scope(db, &self.asset)? else {
            return Ok(false);
        };
        if self.kind == "folder" {
            if occupied(db, &self.asset)? {
                return Ok(false);
            }
            let Some(from) = self.previous.as_deref() else {
                return Ok(false);
            };
            if scope::nearest_registered_series(db, from)?.is_some()
                || !allowed.series_classification_ids.contains(&self.target)
            {
                return Ok(false);
            }
            let name:Option<String>=db.query_row(
                "SELECT c.name||' → '||t.name FROM classification_entries c JOIN classification_entries t
                 WHERE c.id=?1 AND t.id=?2 AND EXISTS(SELECT 1 FROM asset_classifications
                   WHERE asset_id=?3 AND classification_id=c.id)
                 AND NOT EXISTS(SELECT 1 FROM asset_routing_state WHERE asset_id=?3)
                 AND NOT EXISTS(SELECT 1 FROM classification_containers WHERE classification_id=t.id)
                 AND NOT EXISTS(SELECT 1 FROM character_series_suggestion_dismissals
                    WHERE asset_id=?3 AND series_classification_id=t.id)",
                params![from,self.target,self.asset],|r|r.get(0)).optional()?;
            let Some(name) = name else { return Ok(false) };
            self.name = name;
            return Ok(true);
        }
        let current:bool=db.query_row(
            "SELECT EXISTS(SELECT 1 FROM character_autotag_jobs j JOIN character_autotag_evidence e
             USING(asset_id,generation,source_generation,content_hash)
             JOIN character_autotag_predictions p ON p.evidence_id=e.id
             JOIN character_targets t ON t.id=p.target_id
             WHERE j.asset_id=?1 AND j.content_hash=?2 AND j.state='completed' AND e.id=?3
               AND p.target_id=?4 AND p.target_fingerprint=?5 AND p.series_id=t.series_classification_id
               AND NOT EXISTS(SELECT 1 FROM character_decisions WHERE source_asset_id=?1 AND target_id=?4)
               AND NOT EXISTS(SELECT 1 FROM character_tagger_candidates WHERE asset_id=?1 AND reason<>'recommendation')
               AND NOT EXISTS(SELECT 1 FROM character_reference_exclusions WHERE asset_id=?1 AND target_id=?4))",
            params![self.asset,self.hash,self.scan,self.target,self.fingerprint],|r|r.get(0))?;
        if !current {
            return Ok(false);
        }
        let target = lib.read_character_target(db, &self.target)?;
        let Some(series) = target.series_classification_id else {
            return Ok(false);
        };
        // The existing acceptance trigger removes the series-level automatic
        // extras placement. Remember its exact sequence so undo can restore it.
        self.sequence = 0;
        if occupied(db, &self.asset)? {
            let previous:Option<i64>=db.query_row("SELECT r.sequence FROM character_relations r
                JOIN character_decisions d USING(sequence) JOIN character_targets t ON t.id=r.target_id
                WHERE r.asset_id=?1 AND d.asset_hash=?2 AND t.series_classification_id=?3
                  AND t.role='extras' AND t.extras_group_id IS NULL AND d.origin='automatic'
                  AND json_extract(d.reference_snapshot,'$.reason') IN ('auto_unmatched','auto_work_tag')
                  AND NOT EXISTS(SELECT 1 FROM character_relations WHERE asset_id=?1 AND sequence<>r.sequence)",
                params![self.asset,self.hash,series],|r|r.get(0)).optional()?;
            let Some(previous) = previous else {
                return Ok(false);
            };
            self.sequence = previous;
        }
        self.name = target.display_name;
        self.example = target.references.first().and_then(|r| r.asset_id.clone());
        Ok(target.ready
            && target.enabled
            && !target.manual_only
            && target.role == "character"
            && target.fingerprint == self.fingerprint
            && allowed.series_classification_ids.contains(&series))
    }

    fn publish(&mut self, lib: &Library, db: &Connection) -> Result<()> {
        self.stamp = chrono::Utc::now().to_rfc3339();
        match self.kind.as_str() {
            "character" => {
                let target = lib.read_character_target(db, &self.target)?;
                lib.accept_s36_in(db,&target,&self.asset,&self.hash,&json!({
                    "scanId":self.scan,"previousExtras":self.sequence,"prediction":{"engine":"personal-v1","score":self.score,
                        "automaticScope":true},"references":target.usable_references().collect::<Vec<_>>()
                }))?;
            }
            "folder" => {
                self.set_folder(db, Some(self.target.clone()))?;
                scope::record_auto_move(
                    db,
                    &self.asset,
                    self.previous.as_deref().ok_or(Error::Stale)?,
                    scope::ASSIGNMENT_AUTO_WORK_TAG,
                )?;
                self.stamp = db.query_row(
                    "SELECT updated_at FROM asset_routing_state WHERE asset_id=?1",
                    [&self.asset],
                    |r| r.get(0),
                )?;
            }
            "artist" => {
                self.target = artists::assign_assets_in(
                    db,
                    std::slice::from_ref(&self.asset),
                    Some(&self.target),
                    None,
                    &self.stamp,
                )?;
            }
            _ => return Err(Error::Stale),
        }
        Ok(())
    }

    fn set_folder(&self, db: &Connection, id: Option<String>) -> Result<()> {
        Library::set_asset_classification_in(
            db,
            &SetAssetClassification {
                asset_ids: vec![self.asset.clone()],
                classification_id: id,
            },
        )?;
        Ok(())
    }

    fn intact(&self, db: &Connection) -> Result<bool> {
        if !self.normal(db)? {
            return Ok(false);
        }
        let sql = match self.kind.as_str() {
            "artist" => {
                "SELECT EXISTS(SELECT 1 FROM asset_artist_assignments WHERE asset_id=?1
              AND 'artist:'||artist_id=?2 AND source='manual' AND created_at=?3)"
            }
            "folder" => {
                if scope::is_user_corrected(db, &self.asset)?
                    || occupied(db, &self.asset)?
                    || protected(db, &self.asset)?
                {
                    return Ok(false);
                }
                return Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM asset_routing_state r
                    JOIN asset_classifications ac USING(asset_id)
                    WHERE asset_id=?1 AND ac.classification_id=?2 AND r.updated_at=?3
                    AND r.assignment_source='auto_work_tag' AND r.initial_classification_id=?4
                    AND NOT EXISTS(SELECT 1 FROM asset_classifications WHERE asset_id=?1 AND classification_id<>?2))",
                    params![self.asset,self.target,self.stamp,self.previous],|r|r.get(0))?);
            }
            "character" => {
                return Ok(db.query_row("SELECT EXISTS(SELECT 1 FROM character_relations r
                    JOIN character_decisions d USING(sequence) WHERE r.asset_id=?1 AND r.target_id=?2
                    AND r.sequence=?3 AND d.origin='automatic'
                    AND json_extract(d.reference_snapshot,'$.prediction.engine')='personal-v1'
                    AND NOT EXISTS(SELECT 1 FROM character_decisions newer
                      WHERE newer.source_asset_id=?1 AND newer.sequence>d.sequence
                      AND NOT (newer.target_fingerprint='extras-left' AND newer.created_at=d.created_at
                        AND newer.origin='automatic'))
                    AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=?1))",
                    params![self.asset,self.target,self.sequence],|r|r.get(0))?);
            }
            _ => return Ok(false),
        };
        Ok(
            db.query_row(sql, params![self.asset, self.target, self.stamp], |r| {
                r.get(0)
            })?,
        )
    }

    fn undo(&self, lib: &Library, db: &Connection) -> Result<()> {
        match self.kind.as_str() {
            "character" => {
                lib.write_character_decisions(
                    db,
                    DecisionRequest {
                        target_id: self.target.clone(),
                        expected_fingerprint: lib
                            .read_character_target(db, &self.target)?
                            .fingerprint,
                        asset_ids: vec![self.asset.clone()],
                        decision: DecisionKind::Cleared,
                        baseline_fingerprint: None,
                        scan_id: None,
                    },
                )?;
                db.execute("INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,
                    decision,target_fingerprint,reference_snapshot,origin,created_at)
                    SELECT old.target_id,old.asset_id,old.source_asset_id,old.asset_hash,'accepted',
                        old.target_fingerprint,old.reference_snapshot,'automatic',?2
                    FROM character_decisions model JOIN character_decisions old
                      ON old.sequence=json_extract(model.reference_snapshot,'$.previousExtras')
                    JOIN character_targets t ON t.id=old.target_id AND t.role='extras'
                    JOIN character_targets current ON current.id=model.target_id
                      AND current.series_classification_id=t.series_classification_id
                    WHERE model.sequence=?1 AND old.asset_id=model.asset_id AND old.asset_hash=model.asset_hash
                      AND old.origin='automatic' AND EXISTS(SELECT 1 FROM character_decisions cleared
                        WHERE cleared.target_id=old.target_id AND cleared.source_asset_id=model.asset_id
                        AND cleared.created_at=model.created_at AND cleared.target_fingerprint='extras-left')",
                    params![self.sequence,chrono::Utc::now().to_rfc3339()])?;
                lib.character_changes.series_analysed(
                    lib.read_character_target(db, &self.target)?
                        .series_classification_id
                        .as_deref(),
                );
            }
            "folder" => {
                self.set_folder(db, self.previous.clone())?;
                scope::mark_user_corrected(db, &self.asset)?;
            }
            "artist" => {
                db.execute(
                    "DELETE FROM asset_artist_assignments WHERE asset_id=?1 AND created_at=?2",
                    params![self.asset, self.stamp],
                )?;
                artists::collect_empty_artists(db)?;
            }
            _ => return Err(Error::Stale),
        }
        Ok(())
    }
}

fn occupied(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_relations WHERE asset_id=?1)",
        [id],
        |r| r.get(0),
    )?)
}

fn protected(db: &Connection, id: &str) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM character_references WHERE asset_id=?1)
        OR EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=?1)
        OR EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=?1)
        OR EXISTS(SELECT 1 FROM character_member_pending WHERE asset_id=?1)
        OR EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE asset_id=?1)",
        [id],
        |r| r.get(0),
    )?)
}

fn predict(root: &Path, python: &Path, kind: &str) -> Result<Vec<Row>> {
    let setup = || Error::Invalid("Python 선택 필요 · NumPy, SciPy, scikit-learn 설치 환경");
    if !python.is_absolute() || !python.is_file() {
        return Err(setup());
    }
    let mut cmd = Command::new(python);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args(["-I", "-B", "-"])
        .arg(root)
        .arg(kind)
        .env("OPENBLAS_NUM_THREADS", "1")
        .env("MKL_NUM_THREADS", "1")
        .env("OMP_NUM_THREADS", "2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| setup())?;
    let mut input = child.stdin.take().unwrap();
    let out = child.stdout.take().unwrap();
    let input = std::thread::spawn(move || {
        input.write_all(include_bytes!(
            "../../../../character-runtime/personal_decision.py"
        ))
    });
    let output = std::thread::spawn(move || {
        let mut data = Vec::new();
        out.take(16 * 1024 * 1024)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(exit)) => break exit,
            Ok(None) if start.elapsed() < Duration::from_secs(180) => {
                std::thread::sleep(Duration::from_millis(80))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Invalid("분석 시간 초과"));
            }
        }
    };
    match status.code() {
        Some(0) => {}
        Some(11) => return Err(setup()),
        Some(12) => return Err(Error::Invalid("학습할 분류 이력 부족")),
        _ => {
            return Err(Error::Invalid(
                "분석 실패 · Python 환경과 인식 캐시 확인 필요",
            ))
        }
    }
    input.join().map_err(|_| Error::Stale)??;
    Ok(serde_json::from_slice(
        &output.join().map_err(|_| Error::Stale)??,
    )?)
}

fn history(db: &Connection, kind: &str, settings: &Settings) -> Result<Vec<Row>> {
    let mut rows = vec![];
    if kind == "character" {
        let mut query=db.prepare("SELECT r.asset_id,d.asset_hash,t.id,t.display_name,d.sequence,
            json_extract(d.reference_snapshot,'$.prediction.score'),
            (SELECT asset_id FROM character_references WHERE target_id=t.id ORDER BY slot LIMIT 1)
            FROM character_relations r JOIN character_decisions d USING(sequence)
            JOIN character_targets t ON t.id=r.target_id WHERE d.origin='automatic'
              AND json_extract(d.reference_snapshot,'$.prediction.engine')='personal-v1' ORDER BY d.sequence DESC")?;
        for row in query.query_map([], |r| {
            Ok(Row {
                asset: r.get(0)?,
                hash: r.get(1)?,
                target: r.get(2)?,
                name: r.get(3)?,
                sequence: r.get(4)?,
                score: r.get(5)?,
                example: r.get(6)?,
                kind: kind.into(),
                ..Row::default()
            })
        })? {
            let row = row?;
            if row.intact(db)? {
                rows.push(row);
            }
        }
    } else {
        for row in settings.receipts.iter().rev().filter(|r| r.kind == kind) {
            if row.intact(db)? {
                rows.push(row.clone());
            }
        }
    }
    Ok(rows)
}

#[derive(Default)]
pub struct PersonalBatch {
    library: String,
    kind: String,
    history: bool,
    rows: Vec<Row>,
    index: usize,
}

impl PersonalBatch {
    pub fn run(&mut self, editor: &MemoEditor, op: &str, arg: &str) -> Result<Value> {
        let lib = &editor.0;
        let id = lib.library_id()?;
        let path = lib
            .machine_settings_path()
            .or_else(super::machine_settings)
            .or_else(|| {
                super::series::runtime_paths()
                    .ok()
                    .map(|(_, s)| s.with_file_name("library-machine.json"))
            })
            .ok_or(Error::Invalid("PC 설정 위치 확인 필요"))?;
        let mut settings: Settings = machine_settings::entry(&path, &id)?
            .and_then(|mut e| e.extra.remove("personalDecisions"))
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        let save = |s: &Settings| -> Result<()> {
            Ok(machine_settings::set_personal_decisions(
                &path,
                &id,
                serde_json::to_value(s)?,
            )?)
        };
        let mut note = String::new();
        let mut changed = 0;
        match op {
            "setup" => {
                let python = PathBuf::from(arg);
                if !python.is_absolute() || !python.is_file() {
                    return Err(Error::Stale);
                }
                settings.python = Some(python);
                save(&settings)?;
                note = "개인 분류용 Python 저장 완료".into();
            }
            "scan" | "history" | "select" => {
                if !matches!(arg, "character" | "folder" | "artist") {
                    return Err(Error::Stale);
                }
                let mut rows = Vec::new();
                if op == "history" {
                    rows = history(&*lib.connection()?, arg, &settings)?;
                    if rows.is_empty() {
                        note = "되돌릴 수 있는 판정 없음".into();
                    }
                } else if op == "scan" {
                    let python = settings
                        .python
                        .or_else(|| {
                            super::series::runtime()
                                .ok()
                                .map(|r| r.python_path().to_owned())
                        })
                        .ok_or(Error::Invalid("개인 분류용 Python 선택 필요"))?;
                    let candidates = predict(lib.root(), &python, arg)?;
                    let db = lib.connection()?;
                    for mut row in candidates {
                        row.kind = arg.into();
                        if row.eligible(lib, &db)? {
                            rows.push(row);
                        }
                    }
                    note = format!("분석 완료 · 후보 {}장", rows.len());
                }
                *self = Self {
                    library: id.clone(),
                    kind: arg.into(),
                    history: op == "history",
                    rows,
                    index: 0,
                };
            }
            _ if id != self.library || self.rows.is_empty() => return Err(Error::Stale),
            "prev" => self.index = self.index.saturating_sub(1),
            "next" => self.index = (self.index + 1).min(self.rows.len() - 1),
            "one" | "bulk" => {
                let mut db = lib.connection()?;
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut remaining = Vec::new();
                let mut skipped = 0;
                for (index, original) in self.rows.iter().enumerate() {
                    if !(if op == "one" {
                        index == self.index
                    } else {
                        original.bulk()
                    }) {
                        remaining.push(original.clone());
                        continue;
                    }
                    let mut row = original.clone();
                    if self.history {
                        if !row.intact(&tx)? {
                            skipped += 1;
                            continue;
                        }
                        row.undo(lib, &tx)?;
                    } else {
                        if !row.eligible(lib, &tx)?
                            || row.name != original.name
                            || row.sequence != original.sequence
                        {
                            skipped += 1;
                            continue;
                        }
                        row.publish(lib, &tx)?;
                        if row.kind != "character" {
                            settings
                                .receipts
                                .retain(|r| r.kind != row.kind || r.asset != row.asset);
                            settings.receipts.push(row);
                        }
                    }
                    changed += 1;
                }
                // Publish receipts first. Failed commits leave harmless unmatched timestamps.
                // Undo keeps its old receipt until commit and the exact timestamp then expires.
                if changed > 0 && !self.history && self.kind != "character" {
                    save(&settings)?;
                }
                tx.commit()?;
                self.rows = remaining;
                self.index = self.index.min(self.rows.len().saturating_sub(1));
                let title = if self.history { "되돌림" } else { "적용" };
                note = format!("{title} {changed}장 · 변경된 항목 건너뜀 {skipped}장");
            }
            _ => return Err(Error::Stale),
        }
        let current = self.rows.get(self.index);
        Ok(
            json!({"row":current,"kind":self.kind,"history":self.history,
            "position":self.index+1,"total":self.rows.len(),"changed":changed,"note":note,
            "bulk":self.rows.iter().filter(|r|r.bulk()).count()}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::characters::tests::Fixture;

    fn sample(f: &Fixture, kind: &str, target: &str) -> Row {
        let hash = f
            .library
            .connection()
            .unwrap()
            .query_row(
                "SELECT content_hash FROM assets WHERE id='asset-5'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        Row {
            asset: "asset-5".into(),
            hash,
            score: 0.97,
            kind: kind.into(),
            target: target.into(),
            ..Row::default()
        }
    }

    #[test]
    fn separate_character_history_clears_only_the_model_placement() {
        let f = Fixture::new();
        let target = f.ready("Test");
        let mut row = sample(&f, "character", &target.id);
        let db = f.library.connection().unwrap();
        let tx = db.unchecked_transaction().unwrap();
        f.library
            .file_unmatched(&tx, &f.series, &row.asset, &row.hash)
            .unwrap();
        row.sequence = tx.last_insert_rowid();
        row.publish(&f.library, &tx).unwrap();
        let rows = history(&tx, "character", &Settings::default()).unwrap();
        assert_eq!(rows.len(), 1);
        rows[0].undo(&f.library, &tx).unwrap();
        assert!(!rows[0].intact(&tx).unwrap());
        assert!(scope::is_user_corrected(&tx, &row.asset).unwrap());
        assert_eq!(
            tx.query_row(
                "SELECT t.role FROM character_relations r JOIN character_targets t
            ON t.id=r.target_id WHERE r.asset_id=?1",
                [&row.asset],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "extras"
        );
    }

    #[test]
    fn folder_undo_survives_reopening_but_respects_a_correction() {
        let f = Fixture::new();
        f.ready("Test");
        let mut row = sample(&f, "folder", &f.series);
        let settings = f.temp.path().join("machine.json");
        f.library.use_machine_settings(settings);
        {
            let db = f.library.connection().unwrap();
            db.execute("INSERT OR REPLACE INTO character_autotag_control(singleton,broad_folder_scope) VALUES(1,1)",[]).unwrap();
            db.execute("INSERT OR IGNORE INTO character_series(classification_id,auto_classify) VALUES(?1,1)",[&f.series]).unwrap();
            let parent: String = db
                .query_row(
                    "SELECT parent_id FROM classification_entries WHERE id=?1",
                    [&f.series],
                    |r| r.get(0),
                )
                .unwrap();
            db.execute(
                "UPDATE asset_classifications SET classification_id=?1 WHERE asset_id='asset-5'",
                [&parent],
            )
            .unwrap();
            row.previous = Some(parent);
            assert!(row.eligible(&f.library, &db).unwrap());
        }
        let mut batch = PersonalBatch {
            library: f.library.library_id().unwrap(),
            kind: "folder".into(),
            rows: vec![row],
            ..Default::default()
        };
        let editor = MemoEditor(f.library);
        assert_eq!(batch.run(&editor, "bulk", "").unwrap()["changed"], 1);
        let mut reopened = PersonalBatch::default();
        assert_eq!(
            reopened.run(&editor, "history", "folder").unwrap()["total"],
            1
        );
        scope::mark_user_corrected(&*editor.0.connection().unwrap(), "asset-5").unwrap();
        assert_eq!(reopened.run(&editor, "one", "").unwrap()["changed"], 0);
    }

    #[test]
    fn artist_confirmation_is_individual_and_reversible() {
        let f = Fixture::new();
        let mut row = sample(&f, "artist", "sample");
        row.example = Some("asset-0".into());
        row.previous = Some("unknown:none".into());
        let db = f.library.connection().unwrap();
        db.execute(
            "UPDATE assets SET creator_handle='sample' WHERE id='asset-0'",
            [],
        )
        .unwrap();
        let tx = db.unchecked_transaction().unwrap();
        assert!(!row.bulk());
        assert!(row.eligible(&f.library, &tx).unwrap());
        row.publish(&f.library, &tx).unwrap();
        assert!(row.intact(&tx).unwrap());
        row.undo(&f.library, &tx).unwrap();
        assert!(!row.intact(&tx).unwrap());
        assert_eq!(
            tx.query_row(
                "SELECT scope_ref FROM asset_artist_scope WHERE asset_id='asset-5'",
                [],
                |r| r.get::<_, String>(0)
            )
            .unwrap(),
            "unknown:none"
        );
    }
}
