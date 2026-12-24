-- Images left in a broad folder (e.g. 게임) that never had a first-import pass under the
-- current placement rules. Only folders with a configured fallback take part.
WITH RECURSIVE covered(id) AS (
  SELECT classification_id FROM character_series
  UNION SELECT c.id FROM classification_entries c JOIN covered p ON c.parent_id=p.id
)
SELECT a.id
FROM character_broad_folder_fallbacks f
CROSS JOIN asset_classifications ac ON ac.classification_id=f.folder_id
CROSS JOIN assets a ON a.id=ac.asset_id
LEFT JOIN character_autotag_jobs j ON j.asset_id=a.id
WHERE f.folder_id NOT IN (SELECT id FROM covered)
AND a.status='normal' AND a.media_kind='image' AND a.import_source IS NOT 'favorite_cover'
AND (j.state IS NULL OR j.state IN ('completed','superseded'))
AND NOT EXISTS(SELECT 1 FROM character_autotag_evidence e
  WHERE e.asset_id=a.id AND e.id GLOB 'autotag:active:*')
AND NOT EXISTS(SELECT 1 FROM asset_routing_state WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_relations WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_decisions
  WHERE source_asset_id=a.id AND origin='manual' AND decision<>'rejected')
AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_learned_references WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_review_completions WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_member_pending WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_shadow_jobs WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_reference_refresh_items
  WHERE asset_id=a.id AND state IN ('pending','processing'))
-- One folder at a time: every switch reloads all the reference images of its works.
ORDER BY f.folder_id,a.collected_at DESC,a.id
