"""Name-free S36 discovery. Only the native app owns series membership and registration."""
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
    rows = []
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
            rows.append((h, pdq, url, single(feature)))
        reply = {"count": len(rows)}
        if request["finish"]:
            ids = representatives(rows)
            reply["usable"] = len(ids)
            vectors = np.stack([rows[i][3] for i in ids]) if ids else []
            groups = cluster(vectors)
            reply["groups"] = [[ids[j] for j in group] for group in groups]
            if groups:
                series.append(group_centers(vectors, groups))
            rows.clear()
        print(json.dumps(reply), flush=True)


if __name__ == "__main__":
    main()
