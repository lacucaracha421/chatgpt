"""Local trial. Use unit S36 vectors and human labels only, never write placements."""
from collections import defaultdict

import numpy as np

from s36_scoring import distance, knn, same_person


def gallery(states, features, groups):
    """One vote per source. Ambiguous people and contradictory groups do not teach."""
    positives, negatives = {}, {}
    labels = defaultdict(set)
    for h, (event, _) in sorted(states.items(), key=lambda item: item[1][0]["sequence"]):
        decision = event["decision"]
        if event["origin"] != "manual" or decision not in ("accepted", "rejected"):
            continue
        group = groups.get(h, h)
        labels[group].add(decision)
        feature = features.get(h)
        if feature is None or feature.fallback:
            continue
        if decision == "rejected":
            negatives.setdefault(group, feature.vectors)
        elif len(feature.vectors) == 1:
            positives.setdefault(group, feature.vectors[0])
    for g, kinds in labels.items():
        if len(kinds) > 1:
            positives.pop(g, None)
            negatives.pop(g, None)
    return positives, negatives


def visual(query, group, pools):
    """Subtract the closest rejected-image matches on the same query person."""
    if query is None or query.fallback:
        return None
    positive, negative = pools
    pos = [v for g, v in positive.items() if g != group]
    neg = [v for g, v in negative.items() if g != group]
    if len(pos) < 3:
        return None
    own = knn(query.vectors, np.stack(pos))
    nearest = int(own.argmin())
    margin = None
    best = nearest
    if len(neg) >= 3:
        # The closest person in a rejected image gets one vote for the entire image.
        offsets = np.cumsum([0] + [len(v) for v in neg[:-1]])
        other = np.minimum.reduceat(distance(query.vectors, np.concatenate(neg)), offsets, axis=1)
        gap = np.partition(other, 2, axis=1)[:, :3].mean(axis=1) - own
        best = int(gap.argmax())
        margin = float(gap[best])
    return {"distance": float(own[nearest]), "crop": nearest, "margin": margin,
            "marginCrop": best, "positiveGroups": len(pos), "negativeGroups": len(neg)}


def trial(replay, query_hashes, cancelled):
    """Shared by single and batch workers. Replay has already applied the time fence."""
    rows = [{} for _ in query_hashes]
    galleries = {}
    for target in replay.targets:
        if cancelled():
            raise ValueError("Shadow scoring preempted")
        pools = gallery(replay.state[target], replay.features, replay.groups)
        if len(pools[0]) < 3:
            continue
        galleries[target] = pools
        for h, row in zip(query_hashes, rows):
            if cancelled():
                raise ValueError("Shadow scoring preempted")
            evidence = visual(replay.features.get(h), replay.groups.get(h, h), pools)
            if evidence is not None:
                row[target] = evidence
    for h, row in zip(query_hashes, rows):
        if row:
            verification(replay, h, row, galleries, cancelled)
        best = defaultdict(list)
        for value in row.values():
            best[value["crop"]].append(value["distance"])
        for value in row.values():
            value["contested"] = sum(d <= value["distance"] + 0.02
                                     for d in best[value["crop"]]) > 1
    return rows


def personal_score(positive, negative, vector):
    """Balanced ridge regression. Center on the midpoint of the two classes."""
    n, m = len(positive), len(negative)
    x = np.vstack((positive, negative)).astype(np.float64)
    center = (x[:n].mean(axis=0) + x[n:].mean(axis=0)) / 2
    x -= center
    labels = np.r_[np.ones(n), -np.ones(m)]
    weights = np.r_[np.full(n, (n+m)/(2*n)), np.full(m, (n+m)/(2*m))]
    # Use the smaller system so the square matrix never exceeds the S36 width.
    if len(x) <= x.shape[1]:
        coefficients = x.T @ np.linalg.solve(x @ x.T + np.diag(1 / weights), labels)
    else:
        weighted = x.T * weights
        coefficients = np.linalg.solve(weighted @ x + np.eye(x.shape[1]), weighted @ labels)
    return float((vector - center) @ coefficients)


def verification(replay, h, row, galleries, cancelled):
    """Attach review evidence only. Never modify canonical scores or crop selection."""
    query = replay.features[h]
    group = replay.groups.get(h, h)
    scores = {}
    for target in row:
        if cancelled():
            raise ValueError("Shadow scoring preempted")
        positives = [v for g, v in galleries[target][0].items() if g != group]
        scores[target] = knn(query.vectors, np.stack(positives))
    for target, evidence in row.items():
        if cancelled():
            raise ValueError("Shadow scoring preempted")
        d, j = evidence["distance"], evidence["crop"]
        if evidence["positiveGroups"] < 5 or d > 0.16:
            continue
        series = replay.targets[target].get("series_id")
        box = query.boxes[j]
        person = [i for i, other in enumerate(query.boxes) if j == i or same_person(box, other)]
        peers = [float(values[person].min()) for t, values in scores.items()
                 if t != target and replay.targets[t].get("series_id") == series]
        if min(peers, default=1.0) - d < 0.02:
            continue
        pos, neg = galleries[target]
        negatives = [v[0] for g, v in neg.items() if g != group and len(v) == 1]
        vector = query.vectors[j]
        personal = False
        if d <= 0.12 and len(negatives) >= 5:
            positives = [v for g, v in pos.items() if g != group]
            personal = personal_score(positives, negatives, vector) >= 0.5
        # PixAI must still confirm the name when this list is read, including
        # when the nightly tagger finishes after the visual pass.
        multiple = (len(query.vectors) > 1 and len(peers) >= 2
                    and float(np.median(peers)) - d >= 0.07
                    and (len(negatives) < 3 or knn(vector[None], np.stack(negatives))[0] > d))
        if personal or multiple:
            evidence["verification"] = {
                "personal": bool(personal), "multiple": bool(multiple),
                "box": [int(x) for x in box],
            }
