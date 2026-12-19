-- Phase 2A (v2): automatic routing provenance, user-correction protection,
-- and broad-folder unmatched fallback destinations (e.g. 게임 -> 게임 모음).

CREATE TABLE asset_routing_state (
    asset_id TEXT PRIMARY KEY NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    initial_classification_id TEXT REFERENCES classification_entries(id) ON DELETE SET NULL,
    assignment_source TEXT NOT NULL DEFAULT 'manual'
        CHECK(assignment_source IN ('manual', 'user_corrected', 'auto_unmatched', 'auto_work_tag')),
    updated_at TEXT NOT NULL
);

CREATE INDEX asset_routing_state_by_source
    ON asset_routing_state(assignment_source);

CREATE TABLE character_broad_folder_fallbacks (
    folder_id TEXT PRIMARY KEY NOT NULL REFERENCES classification_entries(id) ON DELETE CASCADE,
    fallback_series_id TEXT NOT NULL REFERENCES character_series(classification_id) ON DELETE CASCADE,
    updated_at TEXT NOT NULL
);

PRAGMA user_version = 145;
