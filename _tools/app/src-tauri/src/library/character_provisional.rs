//! A manual character may supply tentative matches but never an automatic
//! score. Recheck its example set on read so corrections retire old guesses.
use super::{Connection, Pending, Result, Value};
use crate::library::{character_scope, character_shadow_review, characters};
use rusqlite::params;
use std::{collections::BTreeMap, path::Path};

type Examples = BTreeMap<String, Vec<String>>;

fn examples(db: &Connection, series: &str) -> Result<Examples> {
    let sql = include_str!("character_provisional.sql")
        .replace(
            "/* conflicts */",
            include_str!("character_manual_conflicts.sql"),
        )
        .replace("/* disabled */", &characters::learning_disabled_sql("d"));
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![series, characters::REFERENCE_COUNT as i64])?;
    let mut examples = Examples::new();
    while let Some(row) = rows.next()? {
        examples.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(examples)
}

pub(in crate::library) fn for_asset(db: &Connection, asset: &str) -> Result<Examples> {
    if let Some(scope) = character_scope::resolve_character_scope(db, asset)? {
        if let [series] = scope.series_classification_ids.as_slice() {
            return examples(db, series);
        }
    }
    Ok(Examples::new())
}

pub(super) fn record(
    db: &Connection,
    pending: &Pending,
    evidence: &Value,
    at: &str,
    origin: &str,
) -> Result<()> {
    // Keep a timestamp even on a miss: a slower history batch must not revive it.
    db.execute(
        "INSERT INTO provisional_v1(asset_id,content_hash,target_id,evidence,scored_at)
        VALUES(?1,?2,?3,?4,?5)
        ON CONFLICT(asset_id) DO UPDATE SET content_hash=excluded.content_hash,
          target_id=excluded.target_id,evidence=excluded.evidence,scored_at=excluded.scored_at
        WHERE ?6='live' OR julianday(excluded.scored_at)>julianday(provisional_v1.scored_at)",
        params![
            pending.asset_id,
            pending.content_hash,
            evidence["target"].as_str(),
            evidence.to_string(),
            at,
            origin
        ],
    )?;
    Ok(())
}

pub(in crate::library) fn predictions(
    root: &Path,
    db: &Connection,
    series: &str,
    asset: Option<&str>,
) -> Result<String> {
    let Some(cache) = character_shadow_review::open_shadow_cache(root)? else {
        return Ok("[]".into());
    };
    if !cache.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='provisional_v1')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok("[]".into());
    }
    let mut stmt = cache.prepare(
        "SELECT asset_id,target_id,content_hash,evidence FROM provisional_v1
        WHERE target_id IS NOT NULL AND (?1 IS NULL OR asset_id=?1)",
    )?;
    let mut rows = stmt.query([asset])?;
    let mut guesses = Vec::new();
    let mut current = None;
    while let Some(row) = rows.next()? {
        if current.is_none() {
            current = Some(examples(db, series)?);
        }
        let target: String = row.get(1)?;
        if let Some(hashes) = current.as_ref().and_then(|x| x.get(&target)) {
            let evidence: Value = serde_json::from_str(&row.get::<_, String>(3)?)?;
            if evidence["hashes"] == serde_json::to_value(hashes)? && evidence["target"] == target {
                guesses.push((
                    row.get::<_, String>(0)?,
                    target,
                    row.get::<_, String>(2)?,
                    hashes.len() >= 3 && evidence["corroborated"] == true,
                ));
            }
        }
    }
    Ok(serde_json::to_string(&guesses)?)
}
