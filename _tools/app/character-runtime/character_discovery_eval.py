"""Read-only, label-blind evaluation of discovery on manual single-character examples."""
from argparse import ArgumentParser
from collections import Counter, defaultdict
from contextlib import closing
import hashlib
import json
from pathlib import Path
import sqlite3

import numpy as np

from character_discovery import (LINK, DIAMETER, cached, cluster, group_centers,
                                 rankings, related_groups, representatives, single)

EXAMPLES = """
WITH manual AS (
    SELECT r.asset_id, min(t.series_classification_id) AS series, min(t.id) AS target
    FROM character_relations r JOIN character_targets t ON t.id=r.target_id
    JOIN character_decisions d ON d.sequence=r.sequence AND d.target_id=r.target_id
    JOIN assets a ON a.id=r.asset_id AND a.content_hash=d.asset_hash
    WHERE t.role='character'
    GROUP BY r.asset_id
    HAVING count(*)=1 AND min(d.origin)='manual' AND min(d.decision)='accepted'
),
named AS (
    SELECT DISTINCT s.asset_id FROM asset_tagger_character_scores s
    JOIN asset_tagger_coverage c ON c.asset_id=s.asset_id AND c.source=s.source
    JOIN tagger_character_vocabulary v ON v.source=s.source AND v.tag=s.tag
    WHERE s.score>=0.85
)
SELECT m.series,a.content_hash,
       CASE WHEN length(a.perceptual_hash)=64 THEN lower(hex(substr(a.perceptual_hash,1,32))) END,
       substr(a.source_url,1,512),m.target,n.asset_id IS NULL
FROM manual m JOIN assets a ON a.id=m.asset_id LEFT JOIN named n ON n.asset_id=a.id
WHERE a.media_kind='image' AND a.status='normal' AND m.series IS NOT NULL
ORDER BY a.collected_at DESC,a.id
"""


def pairs(n):
    return n * (n - 1) // 2


def assess(batches, link, diameter):
    counts = Counter()
    for vectors, truth in batches:
        counts["images"] += len(truth)
        counts["possiblePairs"] += sum(pairs(n) for n in Counter(truth).values())
        groups = cluster(vectors, link, diameter)
        if (link, diameter) == (LINK, DIAMETER):
            suggestions = related_groups(vectors, groups)
            proposed = {tuple(sorted((i, j))) for i, row in enumerate(suggestions) for j in row}
            labels = [set(truth[j] for j in group) for group in groups]
            split = {(i, j) for j, label in enumerate(labels) for i in range(j)
                     if len(label) == 1 and label == labels[i]}
            counts["splitPairs"] += len(split)
            counts["relatedPairs"] += len(proposed)
            counts["correctRelated"] += len(proposed & split)
            eligible = {i for pair in split for i in pair}
            counts["splitGroups"] += len(eligible)
            # The former full list put recommendations ahead of the remaining groups
            # in size order. Evaluate the two displays on the same anchors and peers.
            if eligible:
                for i, (order, _) in enumerate(rankings(group_centers(vectors, groups))):
                    if i not in eligible:
                        continue
                    prior = suggestions[i] + [j for j in range(len(groups))
                                              if j != i and j not in suggestions[i]]
                    for mode, candidates in (("previous", prior), ("nearest", order)):
                        position = next(n for n, j in enumerate(candidates, 1)
                                        if tuple(sorted((i, j))) in split)
                        counts[mode + "First"] += int(position == 1)
                        counts[mode + "Top3"] += int(position <= 3)
                        counts[mode + "PositionSum"] += position
            counts["suggestedSplitGroups"] += sum(
                any(tuple(sorted((i, j))) in split for j in neighbors)
                for i, neighbors in enumerate(suggestions))
        for indices in groups:
            labels = Counter(truth[j] for j in indices)
            counts["groups"] += 1
            counts["grouped"] += len(indices)
            counts["pure"] += int(len(labels) == 1)
            counts["pairs"] += pairs(len(indices))
            counts["correct"] += sum(pairs(n) for n in labels.values())
            counts["wrongMembers"] += len(indices) - max(labels.values())
    return dict(counts)


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--database", type=Path, required=True)
    parser.add_argument("--features", type=Path, required=True)
    parser.add_argument("--split", choices=["development", "heldout"], required=True)
    args = parser.parse_args()
    if not args.features.is_dir():
        parser.error("Expected a feature directory")
    series = defaultdict(list)
    with closing(sqlite3.connect(args.database.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("PRAGMA query_only=ON")
        for row in db.execute(EXAMPLES):
            series[row[0]].append(row[1:])
    # Entire series stay on one side, including their lookalikes. Balance by sample count.
    ordered = sorted(series, key=lambda s: (-len(series[s]), hashlib.sha256(s.encode()).digest()))
    parts = [[], []]
    sizes = [0, 0]
    for s in ordered:
        slot = int(sizes[0] > sizes[1])
        sizes[slot] += len(series[s])
        parts[slot].append(s)
    batches = defaultdict(list)
    for s in parts[int(args.split == "heldout")]:
        examples = series[s]
        rows = [(h, pdq, url, single(cached(args.features, h))) for h, pdq, url, *_ in examples]
        usable = representatives(rows)
        for key in ("all", "noStrongTag"):
            ids = [i for i in usable if key == "all" or examples[i][4]]
            if ids:
                batches[key].append((np.stack([rows[i][3] for i in ids]), [examples[i][3] for i in ids]))
    settings = [(LINK, DIAMETER)]
    if args.split == "development":
        settings = [(n / 100, (n + 4) / 100) for n in (5, 6, 7, 8, 9, 10, 11, 12)]
    print(json.dumps({"split": args.split, "inputCounts": sizes,
                      "metrics": {str(l): {k: assess(v, l, d) for k, v in batches.items()}
                                  for l, d in settings}}))


if __name__ == "__main__":
    main()
