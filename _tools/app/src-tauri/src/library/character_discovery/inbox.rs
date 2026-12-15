use super::{names, Connection, Example, Library, Result};
use rusqlite::params;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inbox {
    seeds: Vec<Seed>,
    targets: Vec<names::Destination>,
    decided: Vec<(String, String)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Seed {
    pub(super) series_id: String,
    series_name: String,
    #[serde(flatten)]
    pub(super) image: Example,
    score: f64,
}

pub(super) fn seeds(c: &Connection, target: Option<&str>) -> rusqlite::Result<Vec<Seed>> {
    c.prepare(include_str!("inbox.sql"))?
        .query_map([target], |r| {
            Ok(Seed {
                series_id: r.get(0)?,
                series_name: r.get(1)?,
                image: Example {
                    asset_id: r.get(2)?,
                    content_hash: r.get(3)?,
                    tag: Some(r.get(4)?),
                    membership_only: !r.get::<_, bool>(6)?,
                },
                score: r.get(5)?,
            })
        })?
        .collect()
}

// Keep decisions pair-specific: another character can still appear in the same image.
const DECIDED: &str = "SELECT source_asset_id,target_id FROM character_decisions d
    WHERE source_asset_id IS NOT NULL AND d.decision IN ('accepted','rejected') AND d.sequence=(
        SELECT MAX(x.sequence) FROM character_decisions x WHERE x.target_id=d.target_id
          AND x.source_asset_id=d.source_asset_id)
    UNION SELECT asset_id,target_id FROM character_references WHERE asset_id IS NOT NULL
    UNION SELECT asset_id,target_id FROM character_learned_references WHERE asset_id IS NOT NULL";

pub(super) fn decided(c: &Connection, target: &str, asset: &str) -> rusqlite::Result<bool> {
    c.query_row(
        "SELECT COALESCE((SELECT decision FROM character_decisions WHERE target_id=?1
        AND source_asset_id=?2 ORDER BY sequence DESC LIMIT 1),'') IN ('accepted','rejected')
        OR EXISTS(SELECT 1 FROM character_references WHERE target_id=?1 AND asset_id=?2)
        OR EXISTS(SELECT 1 FROM character_learned_references WHERE target_id=?1 AND asset_id=?2)",
        params![target, asset],
        |r| r.get(0),
    )
}

impl Library {
    pub fn discovery_inbox(&self) -> Result<Inbox> {
        Ok(self.read_without_lock(|c| {
            let decided = c
                .prepare(DECIDED)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(Inbox {
                seeds: seeds(c, None)?,
                targets: names::destinations(c)?,
                decided,
            })
        })?)
    }
}
