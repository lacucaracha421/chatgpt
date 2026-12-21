WITH RECURSIVE folders(series,id) AS (
  SELECT classification_id,classification_id FROM character_series WHERE auto_classify=1 AND classification_id=?2
  UNION ALL SELECT f.series,c.id FROM folders f JOIN classification_entries c ON c.parent_id=f.id
  WHERE NOT EXISTS(SELECT 1 FROM character_series s WHERE s.classification_id=c.id)
)
SELECT a.id,a.content_hash,e.id,
       json_extract(e.scope_json,'$.recognitionProfile'),r.target_id IS NOT NULL
FROM folders f CROSS JOIN asset_classifications ac ON ac.classification_id=f.id
CROSS JOIN assets a ON a.id=ac.asset_id
LEFT JOIN character_autotag_jobs j ON j.asset_id=a.id
LEFT JOIN character_autotag_evidence e ON e.asset_id=a.id AND j.state='completed' AND e.generation=j.generation
    AND e.source_generation=j.source_generation AND e.content_hash=a.content_hash
LEFT JOIN character_relations r ON r.asset_id=a.id
WHERE a.status='normal' AND a.media_kind='image'
AND (j.state IS NULL OR j.state='superseded' OR
    (j.state='completed' AND j.review_state IN ('unresolved','awaiting_candidates')))
AND (r.target_id IS NULL OR EXISTS(
    SELECT 1 FROM character_targets t JOIN character_decisions d ON d.sequence=r.sequence
    WHERE t.id=r.target_id AND t.role='extras' AND t.series_classification_id=f.series
      AND d.origin='automatic'))
AND NOT EXISTS(SELECT 1 FROM character_relations other WHERE other.asset_id=a.id AND other.target_id<>r.target_id)
AND NOT EXISTS(SELECT 1 FROM character_references WHERE asset_id=a.id)
AND a.id NOT IN (SELECT asset_id FROM character_learned_references WHERE asset_id IS NOT NULL)
AND NOT EXISTS(SELECT 1 FROM asset_routing_state WHERE asset_id=a.id AND assignment_source='user_corrected')
AND NOT EXISTS(SELECT 1 FROM character_decisions d JOIN character_targets t ON t.id=d.target_id
  WHERE d.source_asset_id=a.id AND d.origin='manual' AND d.decision='cleared'
    AND t.role='extras')
AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions WHERE series_id=f.series AND asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_excluded_folders WHERE id=f.id)
AND NOT EXISTS(SELECT 1 FROM character_tagger_pending WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_member_pending WHERE asset_id=a.id)
AND NOT EXISTS(SELECT 1 FROM character_shadow_jobs WHERE asset_id=a.id AND ?1)
AND (e.id IS NULL OR e.id NOT LIKE 'autotag:crossover:%')
ORDER BY r.target_id IS NOT NULL,a.id
