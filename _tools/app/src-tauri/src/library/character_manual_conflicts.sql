-- A hand-created entry may be a collection of different people. Missing
-- names are neutral. Count aliases bound to the same character as one name.
SELECT t.id FROM targets t
CROSS JOIN character_relations r ON r.target_id=t.id
CROSS JOIN character_decisions d ON d.sequence=r.sequence AND d.origin='manual' AND d.decision='accepted'
CROSS JOIN assets a ON a.id=r.asset_id AND a.content_hash=d.asset_hash AND a.status='normal'
CROSS JOIN asset_tagger_character_scores s ON s.asset_id=a.id AND s.source='pixai' AND s.score>=0.85
LEFT JOIN character_target_tagger_tags m ON m.target_id=t.id AND m.tag=s.tag
WHERE NOT (/* disabled */)
  AND NOT EXISTS(SELECT 1 FROM character_reference_exclusions x WHERE x.target_id=t.id AND x.asset_id=a.id)
GROUP BY t.id
HAVING count(DISTINCT CASE WHEN m.tag IS NULL THEN s.tag END)>1
    OR (count(*)>count(m.tag) AND EXISTS(SELECT 1 FROM character_target_tagger_tags x WHERE x.target_id=t.id))
