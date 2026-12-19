SELECT p.target_id, e.asset_id, p.series_id, e.content_hash AS asset_hash
FROM character_autotag_evidence e
CROSS JOIN character_autotag_jobs j ON j.asset_id=e.asset_id AND j.state='completed'
    AND j.generation=e.generation AND j.source_generation=e.source_generation
CROSS JOIN json_each(e.scope_json,'$.crossoverTargets') winner
CROSS JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.target_id=winner.value
CROSS JOIN assets a ON a.id=e.asset_id AND a.content_hash=e.content_hash AND a.status='normal'
CROSS JOIN character_targets t ON t.id=p.target_id AND t.series_classification_id=p.series_id
    AND t.enabled=1 AND t.role='character' AND t.manual_only=0
CROSS JOIN character_series s ON s.classification_id=p.series_id AND s.auto_classify=1
WHERE e.id GLOB 'autotag:crossover:*'
  AND EXISTS(SELECT 1 FROM character_autotag_control WHERE singleton=1 AND broad_folder_scope=1)
  AND NOT EXISTS(SELECT 1 FROM character_series_asset_exclusions x
                 WHERE x.series_id=p.series_id AND x.asset_id=e.asset_id)
  AND NOT EXISTS(SELECT 1 FROM character_excluded_folders WHERE id=p.series_id)
  AND NOT EXISTS(SELECT 1 FROM character_decisions d
                 WHERE d.target_id=p.target_id AND d.source_asset_id=e.asset_id)
  AND EXISTS(WITH RECURSIVE lineage(id) AS (
      SELECT p.series_id UNION SELECT c.parent_id FROM classification_entries c JOIN lineage l ON c.id=l.id
  ) SELECT 1 FROM asset_classifications ac JOIN lineage l ON l.id=ac.classification_id WHERE ac.asset_id=e.asset_id)
