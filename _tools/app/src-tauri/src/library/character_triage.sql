-- One row per asset. Confirmed memberships and remaining person estimates can coexist.
WITH RECURSIVE scope(id,nested) AS (
  SELECT classification_id,0 FROM character_series WHERE classification_id=?1
  UNION ALL SELECT c.id,s.nested OR EXISTS(SELECT 1 FROM character_series r WHERE r.classification_id=c.id)
    FROM classification_entries c JOIN scope s ON c.parent_id=s.id
), local AS MATERIALIZED (
  SELECT ac.asset_id AS id,min(s.nested) AS nested FROM scope s
  CROSS JOIN asset_classifications ac ON ac.classification_id=s.id
  WHERE (?3 IS NULL OR ac.asset_id=?3) GROUP BY ac.asset_id
), named AS MATERIALIZED (
  SELECT id,display_name,enabled,manual_only,revision FROM character_targets
  WHERE series_classification_id=?1 AND role='character'
), linked AS (
  SELECT r.asset_id,r.target_id,0 AS protected FROM named t CROSS JOIN character_relations r ON r.target_id=t.id
  UNION ALL SELECT r.asset_id,r.target_id,1 FROM named t CROSS JOIN character_references r ON r.target_id=t.id
  UNION ALL SELECT r.asset_id,r.target_id,1 FROM named t CROSS JOIN character_learned_references r ON r.target_id=t.id
), confirmed AS (
  SELECT asset_id,min(target_id) AS target,count(DISTINCT target_id) AS n,max(protected) AS protected
  FROM linked GROUP BY asset_id
), evidence(asset_id,target_id,hash,source) AS (
  SELECT value->>0,value->>1,value->>2,CASE WHEN value->>3 THEN 'weak' ELSE 'shadow' END FROM json_each(?2)
  UNION ALL SELECT asset_id,target_id,asset_hash,'tag' FROM character_tagger_pending
    WHERE series_id=?1 AND reason='recommendation'
  UNION ALL SELECT l.id,p.target_id,j.content_hash,
    CASE WHEN j.review_state='unresolved' AND json_array_length(p.result_json,'$.evidence.queryBoxes')=1
         THEN 'single' ELSE 'native' END FROM local l
    CROSS JOIN character_autotag_jobs j ON j.asset_id=l.id AND j.state='completed'
    CROSS JOIN character_autotag_evidence e ON e.asset_id=j.asset_id AND e.generation=j.generation
      AND e.source_generation=j.source_generation AND e.content_hash=j.content_hash
    CROSS JOIN character_autotag_predictions p ON p.evidence_id=e.id AND p.series_id=?1
    WHERE NOT EXISTS(SELECT 1 FROM confirmed c WHERE c.asset_id=l.id)
      -- For full shelves, reject non-recommended rows using the existing partial index
      -- before reading large JSON blobs. Unary + keeps the (series_id,evidence_id)
      -- lookup instead of probing every recommended rowid once for each image.
      AND (?3 IS NOT NULL OR +p.rowid IN (
        SELECT rowid FROM character_autotag_predictions
        WHERE series_id=?1 AND json_extract(result_json,'$.state')='recommended'
      ))
      AND instr(p.result_json,'"recommended"')>0 AND json_extract(p.result_json,'$.state')='recommended'
      AND json_extract(p.result_json,'$.evidence.passed')=1
      AND json_extract(p.result_json,'$.evidence.wholeFallback')=0
  UNION ALL SELECT asset_id,target_id,asset_hash,'member' FROM character_member_pending WHERE series_id=?1
  UNION ALL SELECT asset_id,target_id,asset_hash,'crossover' FROM (/* crossover */) WHERE series_id=?1
), suggestions(asset_id,target_id,hash,source) AS (
  SELECT e.* FROM evidence e JOIN named n ON n.id=e.target_id AND n.enabled AND NOT n.manual_only
  UNION ALL SELECT p.value->>0,n.id,p.value->>2,
    CASE WHEN p.value->>3 THEN 'corroborated' ELSE 'provisional' END FROM json_each(?4) p
    JOIN named n ON n.id=(p.value->>1) AND n.enabled AND n.manual_only
    WHERE (p.value->>4) IS NULL AND NOT EXISTS(SELECT 1 FROM asset_tagger_character_scores s
      WHERE s.asset_id=(p.value->>0) AND s.source='pixai' AND s.score>=0.85
        AND NOT EXISTS(SELECT 1 FROM character_target_tagger_tags m WHERE m.target_id=n.id AND m.tag=s.tag))
      AND NOT EXISTS(SELECT 1 FROM asset_auto_tags a WHERE a.asset_id=(p.value->>0) AND a.score>=0.8
        AND a.tag IN ('multiple_girls','multiple_boys','2girls','2boys','no_humans','text_focus'))
  UNION ALL SELECT p.value->>0,n.id,p.value->>2,'person' FROM json_each(?4) p
    JOIN named n ON n.id=(p.value->>1) AND n.enabled
    JOIN local l ON l.id=(p.value->>0) AND NOT l.nested
    WHERE (p.value->>4) IS NOT NULL
      AND ((n.manual_only AND (p.value->>5) IS NULL) OR (NOT n.manual_only AND n.revision=(p.value->>5)))
      AND EXISTS(SELECT 1 FROM character_series WHERE classification_id=?1 AND auto_classify=1)
      AND NOT EXISTS(SELECT 1 FROM linked b WHERE b.asset_id=l.id AND b.target_id=n.id)
      AND NOT EXISTS(SELECT 1 FROM character_reference_regions b WHERE b.asset_id=l.id
        AND b.asset_hash=(p.value->>2) AND json(b.bounds_json)=json(p.value->6))
      AND NOT EXISTS(SELECT 1 FROM character_relations r JOIN character_decisions d ON d.sequence=r.sequence
        WHERE r.asset_id=l.id AND d.asset_hash=(p.value->>2)
        AND coalesce(json_extract(d.reference_snapshot,'$.prediction.queryCrop'),
                     json_extract(d.reference_snapshot,'$.prediction.bestQueryCrop'))=(p.value->>4))
      AND NOT EXISTS(SELECT 1 FROM asset_classifications ac JOIN character_excluded_folders f
        ON f.id=ac.classification_id WHERE ac.asset_id=l.id)
), valid AS MATERIALIZED (
  SELECT e.*,e.source IN ('corroborated','provisional') AS tentative
  FROM suggestions e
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
), people AS MATERIALIZED (
  SELECT v.asset_id,min(v.target_id) AS first_target,
    json_group_array(json_array(v.target_id,n.display_name)) AS estimates
  FROM valid v JOIN named n ON n.id=v.target_id WHERE v.source='person' GROUP BY v.asset_id
), eligible AS MATERIALIZED (
  -- Keep an existing unique estimate. A provisional tie-breaker is only
  -- allowed among unresolved recommendations for a single detected person.
  SELECT asset_id,CASE
    WHEN count(DISTINCT target_id)=1 THEN min(target_id)
    WHEN count(DISTINCT target_id) FILTER (WHERE NOT tentative)=1 THEN min(target_id) FILTER (WHERE NOT tentative)
    WHEN min(source IN ('single','weak','corroborated'))
      AND count(DISTINCT target_id) FILTER (WHERE source='single')>=2
      AND count(DISTINCT target_id) FILTER (WHERE source='single')=count(DISTINCT target_id) FILTER (WHERE NOT tentative)
      THEN min(target_id) FILTER (WHERE source='corroborated')
  END AS target FROM valid WHERE source<>'person' GROUP BY asset_id
), classified AS (
  SELECT a.id, a.content_hash, c.n, c.protected,coalesce(c.target,p.first_target,e.target) AS target,p.estimates,
  CASE WHEN b.asset_id IS NOT NULL THEN 'extras'
       WHEN x.asset_id IS NOT NULL THEN 'excluded'
       WHEN c.target IS NOT NULL THEN 'confirmed'
       WHEN l.nested OR EXISTS(SELECT 1 FROM asset_classifications ac
            JOIN character_excluded_folders f ON f.id=ac.classification_id WHERE ac.asset_id=l.id) THEN 'blocked'
       WHEN p.first_target IS NOT NULL OR e.target IS NOT NULL THEN 'estimated'
       ELSE 'unclassified' END AS kind
  FROM local l CROSS JOIN assets a ON a.id=l.id
  LEFT JOIN confirmed c ON c.asset_id=l.id
  LEFT JOIN eligible e ON e.asset_id=l.id
  LEFT JOIN people p ON p.asset_id=l.id
  LEFT JOIN character_series_asset_exclusions x ON x.series_id=?1 AND x.asset_id=l.id
  LEFT JOIN character_background b ON b.series_id=?1 AND b.asset_id=l.id
  WHERE a.status='normal' AND a.import_source IS NOT 'favorite_cover'
)
SELECT c.id,c.content_hash,c.kind,coalesce(n.id,''),coalesce(n.display_name,''),
       coalesce(c.n=1 AND NOT c.protected,0),coalesce(c.n,0),
       CASE WHEN c.kind IN ('confirmed','estimated') THEN c.estimates END
FROM classified c LEFT JOIN named n ON n.id=c.target AND c.kind IN ('confirmed','estimated')
