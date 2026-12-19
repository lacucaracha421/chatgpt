-- v2 Phase 1 safety rules for 미등록 (extras) and character groups:
-- 1. Crossover protection: accepting a real character only clears the series-level extras
--    bucket (extras_group_id IS NULL) or the accepted character's own group's extras bucket,
--    preserving other groups' extras memberships.
-- 2. Empty group preservation: removing the last real member no longer auto-deletes the
--    group; groups remain until explicitly dissolved.

DROP TRIGGER IF EXISTS character_extras_leave_on_accept;
CREATE TRIGGER character_extras_leave_on_accept AFTER INSERT ON character_decisions
WHEN NEW.decision='accepted' AND NEW.asset_id IS NOT NULL
 AND EXISTS(SELECT 1 FROM character_targets t WHERE t.id=NEW.target_id AND t.role='character'
            AND t.series_classification_id IS NOT NULL) BEGIN
 INSERT INTO character_decisions(target_id,asset_id,source_asset_id,asset_hash,decision,
  target_fingerprint,baseline_fingerprint,reference_snapshot,origin,created_at)
 SELECT x.id,NEW.asset_id,NEW.source_asset_id,NEW.asset_hash,'cleared','extras-left',NULL,
  '{"reason":"joined_character"}','automatic',NEW.created_at
 FROM character_targets me JOIN character_targets x
  ON x.series_classification_id=me.series_classification_id AND x.role='extras'
 WHERE me.id=NEW.target_id
  AND (
    x.extras_group_id IS NULL
    OR EXISTS(
      SELECT 1 FROM character_group_members m
      WHERE m.target_id=me.id AND m.group_id=x.extras_group_id
    )
  )
  AND EXISTS(SELECT 1 FROM character_relations r WHERE r.target_id=x.id AND r.asset_id=NEW.asset_id);
END;

DROP TRIGGER IF EXISTS character_group_remove_empty;

PRAGMA user_version = 144;
