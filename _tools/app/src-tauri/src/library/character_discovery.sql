WITH RECURSIVE
originals(id) AS (
    SELECT classification_id FROM classification_roles WHERE role='originals'
    UNION SELECT c.id FROM classification_entries c JOIN originals o ON c.parent_id=o.id
),
scope(series_id,id) AS (
    SELECT classification_id,classification_id FROM character_series
    UNION SELECT s.series_id,c.id FROM scope s JOIN classification_entries c ON c.parent_id=s.id
    WHERE NOT EXISTS(SELECT 1 FROM character_series n WHERE n.classification_id=c.id)
),
assigned(asset_id) AS (
    SELECT r.asset_id FROM character_relations r JOIN character_targets t ON t.id=r.target_id
    WHERE t.role='character'
    UNION SELECT asset_id FROM character_references
    UNION SELECT asset_id FROM character_learned_references
),
known(asset_id) AS (
    SELECT DISTINCT s.asset_id FROM asset_tagger_character_scores s
    JOIN character_target_tagger_tags t ON t.tag=s.tag
    JOIN asset_tagger_coverage v ON v.asset_id=s.asset_id AND v.source=s.source
    WHERE s.source='pixai' AND s.score>=0.85 AND t.target_id IS NOT ?1
)
SELECT DISTINCT s.series_id,c.name,a.id,a.content_hash,a.relative_path,
       CASE WHEN length(a.perceptual_hash)=64 THEN lower(hex(substr(a.perceptual_hash,1,32))) END,
       substr(a.source_url,1,512)
FROM scope s JOIN classification_entries c ON c.id=s.series_id
JOIN asset_classifications ac ON ac.classification_id=s.id
JOIN assets a ON a.id=ac.asset_id
WHERE a.status='normal' AND a.media_kind='image'
  AND a.import_source IS NOT 'favorite_cover'
  AND NOT EXISTS(SELECT 1 FROM asset_classifications f WHERE f.asset_id=a.id AND f.classification_id<>ac.classification_id)
  AND NOT EXISTS(SELECT 1 FROM assigned WHERE asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM known WHERE asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.series_id=s.series_id AND x.asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM character_review_completions r JOIN character_autotag_jobs j
      ON j.asset_id=r.asset_id AND j.generation=r.generation AND j.source_generation=r.source_generation WHERE r.asset_id=a.id)
  AND NOT EXISTS(SELECT 1 FROM classification_containers k WHERE k.classification_id=s.series_id)
  AND NOT EXISTS(SELECT 1 FROM asset_classifications f WHERE f.asset_id=a.id AND
      (f.classification_id IN (SELECT id FROM originals) OR f.classification_id IN (SELECT id FROM character_excluded_folders)))
ORDER BY a.collected_at DESC,a.id,s.series_id
