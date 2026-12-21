-- A deliberate background-only decision is also an exclusion from recognition.
-- Old work-only and group memberships are not evidence about the depicted role.
CREATE TABLE character_background (
    series_id TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    PRIMARY KEY (series_id,asset_id),
    FOREIGN KEY (series_id,asset_id) REFERENCES character_series_asset_exclusions(series_id,asset_id) ON DELETE CASCADE
) WITHOUT ROWID;
PRAGMA user_version=146;
