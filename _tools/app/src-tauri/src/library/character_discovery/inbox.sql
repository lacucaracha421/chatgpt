WITH RECURSIVE
scope(series_id,id) AS (
 SELECT classification_id,classification_id FROM character_series
 UNION SELECT s.series_id,c.id FROM scope s JOIN classification_entries c ON c.parent_id=s.id
 WHERE NOT EXISTS(SELECT 1 FROM character_series n WHERE n.classification_id=c.id)
),
originals(id) AS (
 SELECT classification_id FROM classification_roles WHERE role='originals'
 UNION SELECT c.id FROM classification_entries c JOIN originals o ON c.parent_id=o.id
)
SELECT s.series_id,c.name,a.id,a.content_hash,p.tag,p.score,
 EXISTS(SELECT 1 FROM asset_auto_tags u WHERE u.asset_id=a.id AND u.tag='solo'
     AND NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits e WHERE e.asset_id=a.id AND e.tag=u.tag AND e.state='removed'))
 AND NOT EXISTS(SELECT 1 FROM character_relations r WHERE r.asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM asset_tagger_character_scores b WHERE b.asset_id=a.id AND b.source='pixai' AND b.score>=0.85 AND b.tag<>p.tag)
FROM asset_tagger_character_scores p INDEXED BY tagger_scores_suggestion_threshold
JOIN asset_tagger_coverage v ON v.source=p.source AND v.asset_id=p.asset_id
JOIN assets a ON a.id=p.asset_id AND a.status='normal' AND a.media_kind='image'
JOIN asset_classifications ac ON ac.asset_id=a.id
JOIN scope s ON s.id=ac.classification_id
JOIN classification_entries c ON c.id=s.series_id
WHERE p.source='pixai' AND p.score>=0.85
 AND a.import_source IS NOT 'favorite_cover'
 AND NOT EXISTS(SELECT 1 FROM asset_classifications f WHERE f.asset_id=a.id AND f.classification_id<>ac.classification_id)
 AND NOT EXISTS(SELECT 1 FROM originals WHERE id=ac.classification_id)
 AND NOT EXISTS(SELECT 1 FROM character_excluded_folders WHERE id=ac.classification_id)
 AND NOT EXISTS(SELECT 1 FROM classification_containers WHERE classification_id=s.series_id)
 AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x WHERE x.asset_id=a.id AND x.series_id=s.series_id)
 AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_targets t ON t.id=r.target_id WHERE r.asset_id=a.id AND t.role='extras')
 AND NOT EXISTS(SELECT 1 FROM character_review_completions r JOIN character_autotag_jobs j ON j.asset_id=r.asset_id
      AND r.generation=j.generation AND r.source_generation=j.source_generation WHERE r.asset_id=a.id)
 AND NOT EXISTS(SELECT 1 FROM character_suggestion_ignored_tags WHERE tag=p.tag)
 AND NOT EXISTS(SELECT 1 FROM asset_auto_tag_edits e WHERE e.asset_id=a.id AND e.tag=p.tag AND e.state='removed')
 AND NOT EXISTS(SELECT 1 FROM character_target_tagger_tags m WHERE m.tag=p.tag AND m.target_id IS NOT ?1)
ORDER BY p.tag,s.series_id,7 DESC,p.score DESC,a.id
