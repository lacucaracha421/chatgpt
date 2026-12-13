-- Local follow-up work, independent of the disposable S36 score cache.
-- One native owner per library. A row remains pending even during inference.
CREATE TABLE character_shadow_jobs (
    asset_id TEXT PRIMARY KEY NOT NULL REFERENCES character_autotag_jobs(asset_id) ON DELETE CASCADE,
    generation INTEGER NOT NULL,
    native_at TEXT NOT NULL,
    outcomes TEXT NOT NULL CHECK(json_valid(outcomes) AND json_type(outcomes)='object'),
    attempts INTEGER NOT NULL DEFAULT 0,
    retry_at INTEGER NOT NULL DEFAULT (unixepoch()),
    last_error TEXT
);
CREATE INDEX character_shadow_due ON character_shadow_jobs(retry_at);
CREATE INDEX character_shadow_retries ON character_shadow_jobs(retry_at) WHERE attempts>0;
CREATE TRIGGER character_shadow_invalidate
AFTER UPDATE OF generation, state ON character_autotag_jobs
WHEN NEW.generation <> OLD.generation OR NEW.state <> 'completed'
BEGIN
    DELETE FROM character_shadow_jobs WHERE asset_id=NEW.asset_id;
END;

PRAGMA user_version = 143;
