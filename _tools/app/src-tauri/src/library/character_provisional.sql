-- Only hand-picked anchors and learning-enabled manual assignments can
-- seed a suggestion. The worker verifies actual person counts and duplicates.
WITH RECURSIVE scope(id) AS (
  SELECT classification_id FROM character_series WHERE classification_id=?1 AND auto_classify=1
  UNION ALL SELECT c.id FROM classification_entries c JOIN scope s ON c.parent_id=s.id
    WHERE NOT EXISTS(SELECT 1 FROM character_series child WHERE child.classification_id=c.id)
), targets AS MATERIALIZED (
  SELECT id FROM character_targets t WHERE series_classification_id=?1 AND role='character'
    AND enabled=1 AND manual_only=1
    AND (SELECT count(*) FROM character_references WHERE target_id=t.id) < ?2
), conflicts AS (/* conflicts */), seeds(target,asset,hash) AS (
  SELECT t.id,r.asset_id,r.asset_hash FROM targets t JOIN character_references r ON r.target_id=t.id
  UNION ALL
  SELECT t.id,r.asset_id,d.asset_hash FROM targets t CROSS JOIN character_relations r ON r.target_id=t.id
    CROSS JOIN character_decisions d ON d.sequence=r.sequence
    WHERE d.origin='manual' AND d.decision='accepted' AND NOT (/* disabled */)
), allowed AS (
  SELECT DISTINCT s.target,s.hash FROM seeds s
  CROSS JOIN assets a ON a.id=s.asset AND a.content_hash=s.hash AND a.status='normal' AND a.media_kind='image'
  WHERE s.target NOT IN (SELECT id FROM conflicts)
    AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=s.asset AND ac.classification_id IN (SELECT id FROM scope))
    AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=s.asset AND ac.classification_id IN (SELECT id FROM character_excluded_folders))
    AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE series_id=?1 AND asset_id=s.asset)
    AND NOT EXISTS(SELECT 1 FROM character_reference_exclusions WHERE target_id=s.target AND asset_id=s.asset)
    AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id
       WHERE r.asset_id=s.asset AND r.target_id<>s.target AND t.role='character')
    AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=s.asset AND target_id<>s.target)
    AND s.asset NOT IN (SELECT asset_id FROM character_learned_references WHERE asset_id IS NOT NULL)
    AND NOT EXISTS(SELECT 1 FROM asset_auto_tags WHERE asset_id=s.asset AND score>=0.8
       AND tag IN ('multiple_girls','multiple_boys','2girls','2boys','no_humans','text_focus'))
)
-- A person explicitly bound in the reference picker can share a photo
-- with another character. Never fall back to that photo's other boxes.
SELECT target,hash,NULL AS bounds FROM allowed x
WHERE NOT EXISTS(SELECT 1 FROM character_reference_regions b WHERE b.target_id=x.target AND b.asset_hash=x.hash)
UNION ALL
-- Resolve the few references and regions first. Starting with normal
-- assets here scans the entire library once per manual target.
SELECT t.id,b.asset_hash,b.bounds_json FROM targets t
CROSS JOIN character_references r ON r.target_id=t.id
CROSS JOIN character_reference_regions b ON b.target_id=t.id AND b.asset_id=r.asset_id AND b.asset_hash=r.asset_hash
CROSS JOIN assets a ON a.id=r.asset_id AND a.content_hash=b.asset_hash AND a.status='normal' AND a.media_kind='image'
WHERE b.baseline_fingerprint=?3
  AND EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM scope))
  AND NOT EXISTS(SELECT 1 FROM asset_classifications ac WHERE ac.asset_id=a.id AND ac.classification_id IN (SELECT id FROM character_excluded_folders))
  AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE series_id=?1 AND asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM character_reference_exclusions WHERE target_id=t.id AND asset_id=a.id)
ORDER BY 1,2
