//! Durable handoff between the native character pass and S36. The library's
//! single incremental owner reads without claiming: a crash leaves the row due.
use super::{
    character_shadow::Pending,
    characters::{Error, Result},
};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::BTreeMap;

pub(super) struct Work {
    pub pending: Pending,
    pub initial_import: bool,
    generation: i64,
}

#[derive(Debug)]
pub(super) struct Counts {
    pub remaining: usize,
    pub failed: usize,
}

impl Counts {
    pub fn detail(&self) -> String {
        if self.failed == 0 {
            format!("{}개 남음", self.remaining)
        } else {
            format!(
                "{}개 남음 · 실패 {}개 자동 재시도",
                self.remaining, self.failed
            )
        }
    }
}

pub(super) fn counts(c: &Connection) -> Result<Counts> {
    Ok(c.query_row(
        "SELECT (SELECT COUNT(*) FROM character_shadow_jobs),
                (SELECT COUNT(*) FROM character_shadow_jobs WHERE attempts>0)",
        [],
        |r| {
            Ok(Counts {
                remaining: r.get::<_, i64>(0)? as usize,
                failed: r.get::<_, i64>(1)? as usize,
            })
        },
    )?)
}

/// Native callers pass the same transaction that publishes the predictions.
/// The legacy repair path must never reset an existing retry deadline.
pub(super) fn enqueue(c: &Connection, pending: &Pending, generation: Option<i64>) -> Result<()> {
    let written = c.execute(
        "INSERT INTO character_shadow_jobs(asset_id,generation,native_at,outcomes)
         SELECT asset_id,generation,?2,
                CASE WHEN ?6=1 AND cause='ingestion'
                     THEN json_set(?3,'$._headImport',1) ELSE ?3 END
         FROM character_autotag_jobs
         WHERE asset_id=?1 AND state='completed' AND content_hash=?4 AND relative_path=?5
           AND (?6 IS NULL OR generation=?6)
         ON CONFLICT(asset_id) DO NOTHING",
        params![
            pending.asset_id,
            pending.native_at,
            serde_json::to_string(&pending.outcomes)?,
            pending.content_hash,
            pending.relative_path,
            generation
        ],
    )?;
    if generation.is_some() && written != 1 {
        return Err(Error::Stale);
    }
    Ok(())
}

pub(super) fn next(c: &Connection) -> Result<Option<Work>> {
    let row = c
        .query_row(
            "SELECT q.asset_id,q.generation,q.native_at,q.outcomes,j.content_hash,j.relative_path,
                    j.generation=1 AND j.cause='ingestion' AND json_extract(q.outcomes,'$._headImport') IS 1
         FROM character_shadow_jobs q JOIN character_autotag_jobs j ON j.asset_id=q.asset_id
         WHERE q.retry_at<=unixepoch() AND j.generation=q.generation AND j.state='completed'
         ORDER BY q.retry_at,q.rowid LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, String>(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get::<_,bool>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((asset_id, generation, native_at, json, content_hash, relative_path, initial_import)) = row else {
        return Ok(None);
    };
    // A target may have been deleted or disabled while this image waited.
    let outcomes = c
        .prepare(
            "SELECT o.key,o.value FROM json_each(?1) o JOIN character_targets t ON t.id=o.key
         WHERE o.type='text' AND t.enabled=1 AND t.manual_only=0 AND t.role='character'",
        )?
        .query_map([json], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
    Ok(Some(Work {
        generation,
        initial_import,
        pending: Pending {
            asset_id,
            content_hash,
            relative_path,
            outcomes,
            native_at,
        },
    }))
}

impl Work {
    /// Delete in the placement transaction, including a valid no-match. A
    /// rollback leaves the row available even if the score cache was written.
    pub fn finish(&self, c: &Connection) -> Result<bool> {
        Ok(c.execute(
            "DELETE FROM character_shadow_jobs WHERE asset_id=?1 AND generation=?2 AND native_at=?3",
            params![self.pending.asset_id, self.generation, self.pending.native_at],
        )? == 1)
    }

    pub fn retry(&self, c: &Connection, error: &Error) -> Result<()> {
        // Avoid blocking fresh work or spinning on a missing model. Even after
        // repeated errors the row stays visible and is retried every 30 minutes.
        c.execute(
            "UPDATE character_shadow_jobs
             SET attempts=attempts+1,last_error=?4,
                 retry_at=unixepoch()+CASE attempts WHEN 0 THEN 5 WHEN 1 THEN 30
                                          WHEN 2 THEN 120 WHEN 3 THEN 600 ELSE 1800 END
             WHERE asset_id=?1 AND generation=?2 AND native_at=?3",
            params![
                self.pending.asset_id,
                self.generation,
                self.pending.native_at,
                error.to_string().chars().take(512).collect::<String>()
            ],
        )?;
        Ok(())
    }
}
