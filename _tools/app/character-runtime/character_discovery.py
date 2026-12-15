"""S36 discovery with optional person and name evidence. Only the native app owns series membership and registration."""
import argparse
import json
from pathlib import Path
import sys
import zipfile

import numpy as np

from character_encoder import SmallEncoder, effective_feature_id, load_feature, pinned_feature_id
from holdout_rules import is_hash
from replay_eval import duplicate_groups
from s36_scoring import distance, unit

LINK = 0.10
DIAMETER = 0.14


def representatives(rows):
    """Collapse same-post and near-copy groups before counting independent examples."""
    images = {h: {"pdq": [pdq] if pdq else [], "source_urls": [url] if url else []}
              for h, pdq, url, _ in rows}
    groups, _ = duplicate_groups(images)
    chosen = {}
    for i, (h, _, _, vector) in enumerate(rows):
        if vector is not None:
            chosen.setdefault(groups[h], i)
    return list(chosen.values())


def cluster(vectors, link=LINK, diameter=DIAMETER):
    """Join the closest edges first. Check *all* cross-pairs to stop identity chains."""
    if len(vectors) < 2:
        return []
    d = distance(vectors, vectors)
    left, right = np.nonzero(np.triu(d <= link, 1))
    owner = list(range(len(d)))
    members = {i: [i] for i in owner}
    for edge in np.argsort(d[left, right], kind="stable"):
        a, b = owner[left[edge]], owner[right[edge]]
        if a == b:
            continue
        x, y = members[a], members[b]
        if len(x) + len(y) > 200 or np.max(d[np.ix_(x, y)]) > diameter:
            continue
        for idx in y:
            owner[idx] = a
        x.extend(members.pop(b))
    result = []
    for ids in members.values():
        if len(ids) < 2:
            continue
        mean = d[np.ix_(ids, ids)].mean(axis=1)
        result.append([ids[i] for i in np.argsort(mean, kind="stable")])
    return sorted(result, key=lambda ids: (-len(ids), min(ids)))


def group_centers(vectors, groups):
    return unit(np.stack([vectors[g].mean(axis=0) for g in groups]))


def rankings(centers):
    """Rank every sibling. Only a short, close prefix earns a recommendation."""
    for index, center in enumerate(centers):
        scores = distance(center[None, :], centers)[0]
        scores[index] = np.inf
        order = np.argsort(scores, kind="stable")[:-1]
        yield order.tolist(), int(np.count_nonzero(scores[order[:3]] <= 0.13))


def related_groups(vectors, groups):
    if not groups:
        return []
    return [order[:strong] for order, strong in rankings(group_centers(vectors, groups))]


def cached(directory, h):
    path = directory / (h + ".npz")
    if not is_hash(h) or any(p.is_symlink() for p in (path, *path.parents)):
        return None
    try:
        return load_feature(path, h, expected_feature_id=directory.name)
    except (OSError, ValueError, EOFError, KeyError, zipfile.BadZipFile):
        return None


def single(feature):
    if feature is None or feature.fallback or len(feature.vectors) != 1:
        return None
    return unit(feature.vectors)[0]


def main():
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", required=True, type=Path)
    parser.add_argument("--cache", required=True, type=Path)
    parser.add_argument("--augmentation-model", type=Path)
    parser.add_argument("--s36-intra-threads", type=int, default=2)
    parser.add_argument("--s36-inter-threads", type=int, default=1)
    args, _ = parser.parse_known_args()
    identity = effective_feature_id(args.models)
    if identity != pinned_feature_id():
        raise ValueError("S36 feature identity mismatch")
    directory = args.cache / "s36-augmentation-v1" / identity
    encoder = None
    name_pass = None
    rows = []
    multi = []
    series = []
    for line in sys.stdin:
        request = json.loads(line)
        if "rank" in request:
            # The native owner requests this once per series after all clustering
            # windows finish. Stream one row per group to bound message size.
            centers = np.concatenate(series)
            if len(centers) != request["rank"]:
                raise ValueError("Mismatched series size")
            for order, strong in rankings(centers):
                print(json.dumps({"nearest": order, "strong": strong}), flush=True)
            series.clear()
            continue
        for h, pdq, url, source in request["rows"]:
            feature = cached(directory, h)
            if feature is None and source and args.augmentation_model:
                if encoder is None:
                    encoder = SmallEncoder(args.augmentation_model, args.models / "character-detector.onnx",
                                           intra_threads=args.s36_intra_threads,
                                           inter_threads=args.s36_inter_threads)
                try:
                    feature = encoder.extract(source, h)
                except (OSError, ValueError):
                    pass
            if feature is not None and not feature.fallback and len(feature.vectors) > 1:
                multi.append(len(rows))
            rows.append((h, pdq, url, single(feature)))
        reply = {"count": len(rows)}
        if request["finish"]:
            ids = representatives(rows)
            reply["usable"] = len(ids)
            vectors = np.stack([rows[i][3] for i in ids]) if ids else []
            groups = cluster(vectors)
            ranking_groups = groups
            if request.get("named"):
                from discovery_names import NamePass, combine
                requested = ids + multi
                reply.update(usable=len(requested), people=[])
                print(json.dumps(dict(count=len(rows), representatives=requested)), flush=True)
                blocked = set(json.loads(sys.stdin.readline())["startNames"])
                try:
                    if name_pass is None:
                        name_pass = NamePass(args.models, args.cache)
                except (OSError, ValueError):
                    print(json.dumps({"nameError": True}), flush=True)
                    return
                hints = []
                skipped = 0
                for start in range(0, len(requested), 4):
                    batch = requested[start:start+4]
                    print(json.dumps({"need": batch}), flush=True)
                    samples = json.loads(sys.stdin.readline())["nameRows"]
                    for i, sample in zip(batch, samples, strict=True):
                        try:
                            if rows[i][3] is None:
                                for tag in name_pass.people(rows[i][0], sample, blocked):
                                    reply["people"].append([i, tag, True])
                                continue
                            hint = name_pass.classify(rows[i][0], sample, blocked)
                            hints.append(hint)
                            if hint and hint["nameAgreement"]:
                                reply["people"].append([i, hint["character"], False])
                        except (OSError, ValueError):
                            if rows[i][3] is not None:
                                hints.append(None)
                            skipped += 1
                groups, details = combine(vectors, groups, hints)
                # Name-only additions must not pull a visual cluster toward an
                # unrelated sibling. Rank new groups by their checked examples.
                ranking_groups = ranking_groups.copy()
                for group, detail in zip(groups, details):
                    if detail["named"]:
                        core = [j for j in group if j not in detail["review"]]
                        ranking_groups.append(core or group)
                for detail in details:
                    for key in ("extras", "review"):
                        detail[key] = [ids[j] for j in detail[key]]
                reply.update(details=details, skipped=skipped)
            reply["groups"] = [[ids[j] for j in group] for group in groups]
            if groups:
                series.append(group_centers(vectors, ranking_groups))
            rows.clear()
            multi.clear()
        print(json.dumps(reply), flush=True)


if __name__ == "__main__":
    main()
