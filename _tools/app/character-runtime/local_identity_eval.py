"""Read-only, chronological evaluation of local S36 ranking on a SQLite snapshot."""
import argparse
from collections import defaultdict
from contextlib import closing
import json
from pathlib import Path
import sqlite3

from replay_eval import duplicate_groups, time_ns
from character_encoder import load_feature
from holdout_rules import is_hash
from local_identity import gallery, visual
from s36_scoring import unit


def read_snapshot(db):
    db.execute("PRAGMA query_only=ON")
    db.execute("PRAGMA temp_store=MEMORY")
    db.execute("BEGIN")
    images = defaultdict(lambda: {"pdq": [], "source_urls": []})
    for h, pdq, url in db.execute("SELECT content_hash,perceptual_hash,source_url FROM assets"):
        if not is_hash(h):
            continue
        image = images[h]
        if pdq and len(pdq) == 64:
            image["pdq"].append(pdq[:32].hex())
        if url:
            image["source_urls"].append(url)
    # Absent tags are unknown. They are included in the low/absent subset for analysis only.
    tags = {(t, a): score for t, a, score in db.execute("""
        SELECT m.target_id,s.asset_id,MAX(s.score) FROM character_target_tagger_tags m
        JOIN asset_tagger_character_scores s ON s.tag=m.tag AND s.source='pixai'
        JOIN asset_tagger_coverage c ON c.asset_id=s.asset_id AND c.source=s.source
        GROUP BY m.target_id,s.asset_id""")}
    events = defaultdict(list)
    for seq, t, a, h, decision, at, disabled in db.execute("""
        SELECT d.sequence,d.target_id,d.source_asset_id,d.asset_hash,d.decision,d.created_at,
               COALESCE(json_extract(d.reference_snapshot,'$.learningDisabled'),0)
        FROM character_decisions d JOIN character_targets t ON t.id=d.target_id
        JOIN assets a ON a.id=d.source_asset_id AND a.content_hash=d.asset_hash
        WHERE d.origin='manual' AND t.enabled=1 AND t.manual_only=0 AND t.role='character'
          AND a.status='normal' AND a.media_kind='image' ORDER BY d.sequence"""):
        if is_hash(h):
            events[t].append(dict(sequence=seq, origin="manual", asset_hash=h,
                                  decision="cleared" if disabled else decision, at=time_ns(at), disabled=disabled,
                                  pixai=tags.get((t, a))))
    return images, events


def evaluate(images, events, directory):
    groups, _ = duplicate_groups(images)
    features = {}
    hashes = {r["asset_hash"] for rows in events.values() for r in rows}
    for h in sorted(hashes):
        file = directory / (h + ".npz")
        if file.is_symlink() or not file.is_file():
            continue
        feature = load_feature(file, h, expected_feature_id=directory.name)
        if not feature.fallback:
            feature.vectors = unit(feature.vectors)
            features[h] = feature
    pairs, results = 0, []
    for target, rows in events.items():
        # Score once before each pair's first manual label, evaluate against its latest label.
        truth = {r["asset_hash"]: r for r in rows}
        pairs += sum(r["decision"] in ("accepted", "rejected") for r in truth.values())
        states, seen = {}, set()
        batches = defaultdict(list)
        for r in rows:
            batches[r["at"]].append(r)
        for at in sorted(batches):
            for event in batches[at]:
                h = event["asset_hash"]
                if h in seen:
                    continue
                seen.add(h)
                label = truth[h]
                if label["decision"] not in ("accepted", "rejected") or h not in features:
                    continue
                evidence = visual(features[h], groups[h], gallery(states, features, groups))
                if evidence and evidence["margin"] is not None:
                    results.append(dict(**evidence, target=target, pixai=label["pixai"],
                                        accepted=label["decision"] == "accepted"))
            for event in batches[at]:
                h = event["asset_hash"]
                if event["disabled"]:
                    states.pop(h, None)
                else:
                    states[h] = (event, None)

    def summarize(items):
        summary = {"pairs": len(items), "confirmed": sum(r["accepted"] for r in items),
                   "targets": len({r["target"] for r in items})}
        for key in ("distance", "margin"):
            order = sorted(items, key=lambda r: r[key], reverse=key == "margin")
            summary[key] = {str(n): sum(r["accepted"] for r in order[:n])
                            for n in (50, 100, 200, 400) if len(order) >= n}
        return summary

    return {"eligible_manual_pairs": pairs, "usable_image_features": len(features),
            "all_with_both_galleries": summarize(results),
            "pixai_below_030_or_absent": summarize([r for r in results if (r["pixai"] or 0) < .30]),
            "publication_allowed": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--database", required=True, type=Path)
    parser.add_argument("--features", required=True, type=Path)
    args = parser.parse_args()
    if not args.features.is_dir() or not is_hash(args.features.name):
        parser.error("Specify the S36 feature directory named by the encoder hash")
    with closing(sqlite3.connect(args.database.resolve().as_uri() + "?mode=ro", uri=True)) as db:
        images, events = read_snapshot(db)
    print(json.dumps(evaluate(images, events, args.features), indent=2))


if __name__ == "__main__":
    main()
