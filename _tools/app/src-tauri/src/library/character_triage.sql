-- One state per in-scope asset. A guess is a projection, never a relation.
WITH RECURSIVE scope(id,nested) AS (
  SELECT classification_id,0 FROM character_series WHERE classification_id=?1
  UNION ALL SELECT c.id,s.nested OR EXISTS(SELECT 1 FROM character_series r WHERE r.classification_id=c.id)
    FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), local AS MATERIALIZED (
  SELECT ac.asset_id AS id,min(s.nested) AS nested FROM scope s
  CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
  WHERE (?3 IS NULL OR ac.asset_id=?3) GROUP BY ac.asset_id
), named AS MATERIALIZED (
  SELECT id,display_name,enabled,manual_only FROM character_targets
  WHERE series_classification_id=?1 AND role='character'
), linked AS (
  SELECT r.asset_id,r.target_id,0 AS protected FROM named t CROSS JOIN character_relations r ON r.target_id=t.id
  UNION ALL SELECT r.asset_id,r.target_id,1 FROM named t CROSS JOIN character_references r ON r.target_id=t.id
  UNION ALL SELECT r.asset_id,r.target_id,1 FROM named t CROSS JOIN character_learned_references r ON r.target_id=t.id
), confirmed AS (
  SELECT asset_id,min(target_id) AS target,count(DISTINCT target_id) AS n,max(protected) AS protected
  FROM linked GROUP BY asset_id
), evidence(asset_id,target_id,hash) AS (
  SELECT value->>0,value->>1,value->>2 FROM json_each(?2)
  UNION ALL SELECT asset_id,target_id,asset_hash FROM character_tagger_pending
    WHERE series_id=?1 AND reason='recommendation'
  UNION ALL SELECT l.id,p.target_id,j.content_hash FROM local l
    CROSS JOIN character_autotag_jobs j ON j.asset_id=l.id AND j.state='completed'
    CROSS JOIN character_autotag_evidence e ON e.asset_id=j.asset_id AND e.generation=j.generation
      AND e.source_generation=j.source_generation AND e.content_hash=j.content_hash
    CROSS JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.series_id=?1
    WHERE NOT EXISTS(SELECT 1 FROM confirmed c WHERE c.asset_id=l.id)
      AND instr(p.result_json,'"recommended"')>0 AND json_extract(p.result_json,'$.state')='recommended'
      AND json_extract(p.result_json,'$.evidence.passed')=1
      AND json_extract(p.result_json,'$.evidence.wholeFallback')=0
  UNION ALL SELECT asset_id,target_id,asset_hash FROM character_member_pending WHERE series_id=?1
  UNION ALL SELECT asset_id,target_id,asset_hash FROM (/* crossover */) WHERE series_id=?1
), eligible AS MATERIALIZED (
  SELECT e.asset_id,min(e.target_id) AS target
  FROM evidence e JOIN named n ON n.id=e.target_id AND n.enabled AND NOT n.manual_only
  JOIN assets a ON a.id=e.asset_id AND a.content_hash=e.hash AND a.status='normal' AND a.media_kind='image'
  WHERE (?3 IS NULL OR e.asset_id=?3)
    AND NOT EXISTS(SELECT 1 FROM character_tagger_candidates v
      WHERE v.asset_id=e.asset_id AND v.target_id=e.target_id AND v.reason='veto')
    AND NOT EXISTS(SELECT 1 FROM character_decisions d
      WHERE d.source_asset_id=e.asset_id AND d.target_id=e.target_id AND d.decision IN ('cleared','rejected')
      AND d.sequence=(SELECT max(x.sequence) FROM character_decisions x WHERE x.source_asset_id=e.asset_id AND x.target_id=e.target_id)
      AND CASE WHEN json_valid(d.reference_snapshot) THEN json_extract(d.reference_snapshot,'$.reason') IS NOT 'triage_undo' ELSE 1 END)
    AND NOT EXISTS(SELECT 1 FROM character_review_completions c JOIN character_autotag_jobs j ON c.asset_id=j.asset_id
      AND c.generation=j.generation AND c.source_generation=j.source_generation WHERE c.asset_id=e.asset_id)
  GROUP BY e.asset_id HAVING count(DISTINCT e.target_id)=1
), classified AS (
  SELECT a.id, a.content_hash, c.n, c.protected,coalesce(c.target,e.target) AS target,
  CASE WHEN b.asset_id IS NOT NULL THEN 'extras'
       WHEN x.asset_id IS NOT NULL THEN 'excluded'
       WHEN c.target IS NOT NULL THEN 'confirmed'
       WHEN l.nested OR EXISTS(SELECT 1 FROM asset_classifications ac
            JOIN character_excluded_folders f ON f.id=ac.classification_id WHERE ac.asset_id=l.id) THEN 'blocked'
       WHEN e.target IS NOT NULL THEN 'estimated'
       ELSE 'unclassified' END AS kind
  FROM local l CROSS JOIN assets a ON a.id=l.id
  LEFT JOIN confirmed c ON c.asset_id=l.id
  LEFT JOIN eligible e ON e.asset_id=l.id
  LEFT JOIN character_series_asset_exclusions x ON x.series_id=?1 AND x.asset_id=l.id
  LEFT JOIN character_background b ON b.series_id=?1 AND b.asset_id=l.id
  WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
)
SELECT c.id,c.content_hash,c.kind,coalesce(n.id,''),coalesce(n.display_name,''),
       coalesce(c.n=1 AND NOT c.protected,0),coalesce(c.n,0)
FROM classified c LEFT JOIN named n ON n.id=c.target AND c.kind IN ('confirmed','estimated')
