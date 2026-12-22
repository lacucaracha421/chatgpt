//! A manual character may supply tentative matches but never an automatic
//! score. Recheck its example set on read so corrections retire old guesses.
use super::{Connection, Pending, Result, Value};
use crate::library::{character_scope, character_shadow_review, characters};
use rusqlite::params;
use std::{collections::BTreeMap, path::Path};

type Examples = BTreeMap<String, Vec<Value>>;

fn examples(db: &Connection, series: &str) -> Result<Examples> {
    let sql = include_str!("character_provisional.sql")
        .replace(
            "/* conflicts */",
            include_str!("character_manual_conflicts.sql"),
        )
        .replace("/* disabled */", &characters::learning_disabled_sql("d"));
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![
        series,
        characters::REFERENCE_COUNT as i64,
        crate::library::character_worker::BASELINE
    ])?;
    let mut examples = Examples::new();
    while let Some(row) = rows.next()? {
        let hash: String = row.get(1)?;
        let example = match row.get::<_, Option<String>>(2)? {
            None => Value::String(hash),
            Some(bounds) => serde_json::json!({
                "contentHash":hash, "baselineFingerprint":crate::library::character_worker::BASELINE,
                "bounds":serde_json::from_str::<[u32;4]>(&bounds)?
            }),
        };
        examples.entry(row.get(0)?).or_default().push(example);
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

// Both publication and the estimate cache use the same per-person floor.
// A head pass is review evidence only, even when it wins by a wide margin.
pub(super) fn supported(row: &Value) -> bool {
    let (Some(d), Some(peers), Some(bounds)) = (
        row["distance"].as_f64(),
        row["peers"].as_array(),
        crate::library::character_scan::box_region(&row["bounds"]),
    ) else {
        return false;
    };
    let max_distance = match row["support"].as_u64() {
        Some(1) if row["hashes"].is_array() => 0.10,
        Some(2) if row["hashes"].is_array() => 0.12,
        Some(3..) if !peers.is_empty() => 0.16,
        Some(3..) => 0.12,
        _ => return false,
    };
    row["crop"].as_u64().is_some_and(|i| i < 8)
        && bounds[0] < bounds[2]
        && bounds[1] < bounds[3]
        && (-0.00001..=max_distance).contains(&d)
        && peers
            .iter()
            .all(|p| p.as_f64().is_some_and(|v| v - d >= 0.04 && v <= 1.00001))
}

pub(super) fn record(
    db: &Connection,
    pending: &Pending,
    response: &Value,
    at: &str,
    origin: &str,
) -> Result<()> {
    let evidence = if let Some(people) = response["people"].as_array() {
        let mut matches = Vec::new();
        for person in people.iter().filter(|p| supported(p)) {
            let mut item = person.clone();
            item.as_object_mut().unwrap().remove("peers");
            matches.push(item);
        }
        serde_json::json!({"people":matches})
    } else {
        response["provisional"].clone()
    };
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
            evidence["target"]
                .as_str()
                .or_else(|| evidence["people"][0]["target"].as_str()),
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
        let evidence: Value = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let people = evidence["people"].as_array();
        let entries = people
            .map(Vec::as_slice)
            .unwrap_or_else(|| std::slice::from_ref(&evidence));
        for entry in entries {
            let Some(target) = entry["target"].as_str() else {
                continue;
            };
            if !entry["hashes"].is_null() {
                if current.is_none() {
                    current = Some(examples(db, series)?);
                }
                let Some(hashes) = current.as_ref().and_then(|x| x.get(target)) else {
                    continue;
                };
                if entry["hashes"] != serde_json::to_value(hashes)? {
                    continue;
                }
            } else if people.is_none() || !entry["revision"].is_i64() {
                continue;
            }
            guesses.push(serde_json::json!([
                row.get::<_, String>(0)?,
                target,
                row.get::<_, String>(2)?,
                entry["hashes"].as_array().is_some_and(|v| v.len() >= 3)
                    && entry["corroborated"] == true,
                entry["crop"],
                entry["revision"],
                entry["bounds"]
            ]));
        }
    }
    Ok(serde_json::to_string(&guesses)?)
}
