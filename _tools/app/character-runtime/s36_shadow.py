"""Incremental shadow scoring on the existing worker; no database access.

Only the queued query may extract features. Gallery features are validated cache
reads, never a historical extraction sweep. Replay fixes each manual witness at
its event time using references, then exposes it immediately after that event.
"""
from pathlib import Path
import json
import hashlib
import zipfile
from collections import OrderedDict

import numpy as np

from character_augmentation import S36FeatureCache
from character_encoder import effective_feature_id, load_feature
from runtime import sha256
from s36_scoring import knn, unit
from local_identity import trial
from anime_head import add_matches, additional_vectors


def check_cancel(cancelled):
    if cancelled():
        raise ValueError("Shadow scoring preempted")


def extract_query(model, request, cancelled=lambda: False, *, keep_fallback=False):
    """Reuse the primary scan, or extract a missing explicit history query."""
    check_cancel(cancelled)
    if request["mediaKind"] != "image":
        return None
    if sha256(Path(request["path"])) != request["hash"]:
        raise ValueError("Shadow source hash changed")
    cache = S36FeatureCache(model.cache_root, cleanup=False, models=getattr(model, "models", None))
    h = request["hash"]
    feature = cached_feature(cache, h, allow_fallback=True)
    if feature is None:
        feature = model.encoder_for().extract(Path(request["path"]), h)
        check_cancel(cancelled)
        cache.write(feature)
    return None if feature.fallback and not keep_fallback else feature


def score(data, features, query_hash, now, cancelled=lambda: False, groups=None, crops=None, local=None,
          heads=None, fallback=None, on_heads=None, people=None):
    # The calibration's group, reference resolution and witness implementation,
    # not a second approximate scorer. Import lazily: baseline never depends on it.
    from replay_eval import Replay, duplicate_groups, time_ns
    if groups is None:
        groups, _ = duplicate_groups(data["images"], features, cancelled=cancelled)
    replay = Replay(data, features, groups, lag=0, witness="references", policy=data.get("policy"))
    events = []
    for row in data["decisions"]:
        if row["origin"] == "manual" and time_ns(row["created_at"]) < now:
            events.append({**row, "time": time_ns(row["created_at"])})
    # Replay.run handles simultaneous labels without feeding them into each other.
    replay.run([], sorted(events, key=lambda row: (row["time"], row["sequence"])), cancelled=cancelled)
    replay.release(now)
    if local is not None and fallback is None:
        local.update(trial(replay, [query_hash], cancelled)[0])
    query = features.get(query_hash)
    review = {} if local is not None and heads is not None else None
    result = {}
    for target in data["targets"]:
        check_cancel(cancelled)
        positive, _, _ = replay.gallery(target["id"], query_hash, now)
        if review is not None:
            review[target["id"]] = positive
        if query is not None and not query.fallback and positive:
            pool = np.stack(list(positive.values()))
            per_crop = knn(query.vectors, pool)
            if people is not None and len(query.vectors) > 1:
                people[target["id"]] = (pool, len({groups.get(k, k) for k in positive}), per_crop)
            result[target["id"]] = float(per_crop.min())
            if crops is not None:
                # The person crop that decided the image score (one person, one character).
                crops[target["id"]] = int(np.argmin(per_crop))
        else:
            result[target["id"]] = None
    if review is not None:
        whole = fallback is not None and len(heads) == 0
        vectors = unit(fallback.vectors) if whole else heads
        add_matches(review, groups, vectors, local, cancelled, whole=whole)
        if on_heads is not None and not whole:
            on_heads(replay, heads)
    return result


def cached_feature(cache, h, *, allow_fallback=False):
    path = cache.path(h)
    if any(p.is_symlink() for p in [path, *path.parents]):
        raise ValueError("S36 cache path must not contain symlinks")
    try:
        feature = load_feature(path, h, expected_feature_id=cache.identity)
    except (OSError, ValueError, KeyError, EOFError, zipfile.BadZipFile):
        return None
    return None if feature.fallback and not allow_fallback else feature


def provisional_gallery(model, cache, data, cancelled):
    """Read single-person examples separately so they cannot change automatic scores."""
    from holdout_rules import is_hash
    gallery = {}
    if not data.get("provisional"):
        return gallery
    resident = getattr(model, "shadow_features", None)
    if not isinstance(resident, GalleryFeatures) or resident.root != cache.root:
        resident = model.shadow_features = GalleryFeatures(cache)
    from reference_regions import project_reference
    for target, hashes in data["provisional"].items():
        examples = {}
        for example in hashes:
            check_cancel(cancelled)
            region = example if isinstance(example, dict) else None
            h = region.get("contentHash") if region is not None else example
            feature = resident.read(cache, h) if is_hash(h) else None
            if feature is None:
                continue
            try:
                selected, status, _ = project_reference(feature, region)
            except ValueError:
                continue
            if status in ("single", "selected"):
                examples[h] = selected.vectors[0]
        if examples:
            gallery[target] = (hashes, examples)
    return gallery


def person_matches(data, gallery, groups, h, query, pools, heads=None, context=None):
    """Compare rivals on the same person. A head can suggest, never place."""
    if query is None or query.fallback or len(query.vectors) < 2:
        return None
    targets = {t["id"]: t for t in data["targets"]}
    if len({t.get("series_id") for t in targets.values()}) > 1:
        return None
    for t, (_, examples) in gallery.items():
        unique = {groups.get(k, k): v for k, v in examples.items()}
        unique.pop(groups.get(h, h), None)
        if unique:
            pool = np.stack(list(unique.values()))
            pools[t] = (pool, len(unique), knn(query.vectors, pool))
    if not pools:
        return None

    def area(b):
        return (b[2]-b[0]) * (b[3]-b[1])

    def winners(boxes, distances, head):
        largest = max(map(area, boxes))
        for i, box in enumerate(boxes):
            if area(box) < largest * .20:
                continue
            if head:
                x, y, r, b = box
                w, height = context["size"] if "size" in context else context["image"].size
                if min(r-x, b-y) < 36 or area(box) < .008 * w * height:
                    continue
                # Head indices are not body indices. Require one enclosing body.
                containing = [j for j, (l, top, right, bottom) in enumerate(query.boxes)
                              if l <= (x+r)/2 <= right and top <= (y+b)/2 <= bottom]
                if len(containing) != 1:
                    continue
                crop = containing[0]
            else:
                crop = i
            ranked = sorted((float(ds[i]), t) for t, ds in distances.items())
            d, t = ranked[0]
            support = pools[t][1]
            rivals = [v for v, _ in ranked[1:]]
            if support < 3 and t not in gallery:
                continue
            limit = .16 if rivals and support >= 3 else (.10 if support == 1 else .12)
            if d > limit or (rivals and rivals[0]-d < .04):
                continue
            row = dict(target=t, crop=crop, bounds=list(query.boxes[crop]), distance=d,
                       support=support, head=head, peers=rivals)
            if t in gallery:
                row["hashes"] = gallery[t][0]
            else:
                row["revision"] = targets[t].get("revision")
            yield row

    body = list(winners(query.boxes, {t: p[2] for t, p in pools.items()}, False))
    if heads is not None and context and context.get("heads") and len(heads) == len(context["heads"]):
        body.extend(winners(context["heads"], {t: knn(heads, p[0]) for t, p in pools.items()}, True))
    # Resolve duplicate boxes once. Disagreement over one person is not a second identity.
    from anime_head import _overlap
    chosen = {}
    for row in sorted(body, key=lambda x: (x["head"], x["distance"])):
        if any(other["target"] != row["target"] and _overlap(row["bounds"], other["bounds"]) >= .5
               for other in body):
            continue
        chosen.setdefault(row["target"], row)
    return list(chosen.values())


def provisional_match(gallery, groups, h, query, scores):
    if not gallery or query is None or query.fallback or len(query.vectors) != 1:
        return None
    ranked = []
    for target, (hashes, examples) in gallery.items():
        unique = {groups.get(key, key): vector for key, vector in examples.items()}
        unique.pop(groups.get(h, h), None)
        if unique:
            distance = float(knn(query.vectors, np.stack(list(unique.values())))[0])
            ranked.append((distance, target, hashes, len(unique)))
    if not ranked:
        return None
    ranked.sort()
    best, target, hashes, count = ranked[0]
    # A lone example has no independent corroboration. Require a closer match
    # and keep a margin over both published and provisional competitors.
    rivals = [d for d in scores.values() if d is not None]
    if len(ranked) > 1:
        rivals.append(ranked[1][0])
    margin = min(rivals, default=1.) - best
    if best <= (0.10 if count == 1 else 0.12) and margin >= 0.02:
        match = {"target": target, "hashes": hashes}
        # Only a full three-neighbour comparison can break an unresolved
        # tie between weak recommendations for the same single person.
        if count >= 3 and best <= 0.10 and margin >= 0.04:
            match["corroborated"] = True
        return match
    return None


def handle(model, request, cancelled=lambda: False):
    if "queries" in request:
        return handle_batch(model, request, cancelled)
    from replay_eval import time_ns
    check_cancel(cancelled)
    identity = effective_feature_id(getattr(model, "models", None))
    if request["featureId"] != identity:
        raise ValueError("Shadow S36 feature identity mismatch")
    snapshot = Path(request["snapshotPath"])
    if snapshot.stat().st_size > 32 * 1024 * 1024:
        raise ValueError("Shadow metadata exceeds budget")
    data = json.loads(snapshot.read_text(encoding="utf-8"))
    ids = [row["id"] for row in data["targets"]]
    if ids != request["targets"] or len(set(ids)) != len(ids) or not (ids or data.get("provisional")):
        raise ValueError("Shadow target roster mismatch")
    from holdout_rules import is_hash
    if not is_hash(request["hash"]):
        raise ValueError("Invalid query hash")
    features = {}
    cache = S36FeatureCache(model.cache_root, implementation=identity, cleanup=False)
    hashes = {row["asset_hash"] for row in data["references"]}
    hashes.update(row["asset_hash"] for row in data["decisions"])
    # No automatic labels or other targets are included in the native snapshot.
    for h in sorted(hashes):
        check_cancel(cancelled)
        if not is_hash(h):
            continue
        feature = cached_feature(cache, h)
        if feature is not None:
            feature.vectors = unit(feature.vectors)
            features[h] = feature
    if request.get("cachedOnly", False):
        # Pure cache read: no image decode, detector, encoder or cache writes.
        query = cached_feature(cache, request["hash"])
    else:
        query = extract_query(model, request, cancelled, keep_fallback=True)
    fallback = query if query is not None and query.fallback else None
    if fallback is not None:
        query = None
    if query is not None:
        query.vectors = unit(query.vectors)
        features[request["hash"]] = query
    # A fallback/missing query must not inherit a gallery copy of itself.
    else:
        features.pop(request["hash"], None)
    # One bounded cache per resident worker. Metadata changes invalidate it,
    # including uncached bridge images; target/decision changes do not.
    from replay_eval import duplicate_groups
    group_key = hashlib.sha256(json.dumps(data["images"], sort_keys=True).encode()).hexdigest()
    saved = getattr(model, "shadow_groups", None)
    if not isinstance(saved, tuple) or saved[0] != group_key:
        groups, _ = duplicate_groups(data["images"], cancelled=cancelled)
        model.shadow_groups = (group_key, groups)
    else:
        groups = saved[1]
    gallery = provisional_gallery(model, cache, data, cancelled)
    person_context = {} if query is not None and len(query.boxes) > 1 else None
    if not ids:
        heads = (additional_vectors(model, request, query, cancelled, person_context)
                 if person_context is not None and gallery else None)
        check_cancel(cancelled)
        return {"type": "s36_shadow_result", "assetId": request["assetId"],
                "queryAvailable": query is not None, "contentHash": request["hash"],
                "featureId": identity, "scores": {}, "crops": {}, "localVisual": {},
                "provisional": provisional_match(gallery, groups, request["hash"], query, {}),
                "people": person_matches(data, gallery, groups, request["hash"], query, {},
                                         heads, person_context)}
    crops, local = {}, {}
    context = {} if request.get("initialImport") or data.get("localQuery", {}).get("names") else None
    people = {}
    heads = additional_vectors(model, request, fallback if fallback is not None else query, cancelled,
                               context if context is not None else person_context)

    def on_heads(replay, vectors):
        if not request.get("initialImport") or not context or cancelled():
            return
        from anime_head import corroborate
        corroborate(model, replay, request["hash"], vectors, context, local, cancelled)

    scores = score(data, features, request["hash"], time_ns(request["scoredAt"]), cancelled,
                   groups=groups, crops=crops, local=local, heads=heads, fallback=fallback,
                   on_heads=on_heads, people=people)
    check_cancel(cancelled)
    if query is not None:
        from haruka_review import add_review
        add_review(model, request, data, local, cancelled)
        check_cancel(cancelled)
    if context:
        from anime_head import review_names
        review_names(model, context, data.get("localQuery", {}).get("names", {}), scores, local, cancelled)
        check_cancel(cancelled)
    return {"type": "s36_shadow_result", "assetId": request["assetId"],
            "queryAvailable": query is not None and not query.fallback,
            "contentHash": request["hash"], "featureId": identity,
            "scores": scores, "crops": crops, "localVisual": local,
            "provisional": provisional_match(gallery, groups, request["hash"], query, scores),
            "people": person_matches(data, gallery, groups, request["hash"], query, people,
                                     heads, context or person_context)}


MAX_BATCH_QUERIES = 32
MAX_RESIDENT_FEATURES = 8192
MAX_RESIDENT_BYTES = 128 * 1024 * 1024


class GalleryFeatures:
    """Bounded raw-cache views; metadata is always replayed from the new snapshot.

    Root/feature identity changes discard all entries. File replacement, removal,
    or modification invalidates individual entries, including previously missing
    ones. Keep the original unit() arithmetic exactly once per loaded feature.
    """
    def __init__(self, cache):
        self.root = cache.root
        self.entries = OrderedDict()
        self.bytes = 0

    def read(self, cache, h):
        path = cache.path(h)
        if any(p.is_symlink() for p in [path, *path.parents]):
            raise ValueError("S36 cache path must not contain symlinks")
        try:
            stat = path.stat()
            signature = (stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns)
        except OSError:
            signature = None
        saved = self.entries.pop(h, None)
        if saved is not None:
            self.bytes -= saved[2]
        if saved is not None and saved[0] == signature:
            entry = saved
        else:
            feature = cached_feature(cache, h)
            if feature is not None:
                feature.vectors = unit(feature.vectors)
            entry = (signature, feature, 0 if feature is None else feature.vectors.nbytes)
        self.entries[h] = entry
        self.bytes += entry[2]
        while len(self.entries) > MAX_RESIDENT_FEATURES or self.bytes > MAX_RESIDENT_BYTES:
            self.bytes -= self.entries.popitem(last=False)[1][2]
        return entry[1]


def score_batch(data, features, query_hashes, now, cancelled=lambda: False, groups=None, local=None,
                heads=None, people=None, gallery=None, contexts=None):
    """Replay once, retaining query-dependent reference resolution and float order."""
    from replay_eval import Replay, duplicate_groups, time_ns
    check_cancel(cancelled)
    if groups is None:
        groups, _ = duplicate_groups(data["images"], features, cancelled=cancelled)
    replay = Replay(data, features, groups, lag=0, witness="references", policy=data.get("policy"))
    events = [{**row, "time": time_ns(row["created_at"])} for row in data["decisions"]
              if row["origin"] == "manual" and time_ns(row["created_at"]) < now]
    replay.run([], sorted(events, key=lambda row: (row["time"], row["sequence"])), cancelled=cancelled)
    replay.release(now)
    if local is not None:
        local.extend(trial(replay, query_hashes, cancelled))
    positives, reference_groups = {}, {}
    for target in data["targets"]:
        check_cancel(cancelled)
        t = target["id"]
        reference_groups[t] = {groups.get(r["asset_hash"], r["asset_hash"])
                               for r in data["references"] if r["target_id"] == t}
    results = []
    for index, h in enumerate(query_hashes):
        check_cancel(cancelled)
        query, result = features.get(h), {}
        pools = {}
        vectors = heads.get(h) if heads and local is not None else None
        review = {} if vectors is not None else None
        group = groups.get(h, h)
        for target in data["targets"]:
            check_cancel(cancelled)
            t = target["id"]
            if group in reference_groups[t]:
                # Excluding an anchor can change automatic multi-person choices.
                # Reuse Replay's resolved-reference cache, never replay events.
                positive = replay.gallery(t, h, now)[0]
            else:
                if t not in positives:
                    # None cannot equal a hash/group in the snapshot.
                    positives[t] = replay.gallery(t, None, now)[0]
                positive = {key: v for key, v in positives[t].items()
                            if groups.get(key, key) != group}
            if review is not None:
                review[t] = positive
            result[t] = None
            if query is not None and not query.fallback and positive:
                pool = np.stack(list(positive.values()))
                per_crop = knn(query.vectors, pool)
                result[t] = float(per_crop.min())
                if people is not None and len(query.vectors) > 1:
                    pools[t] = (pool, len({groups.get(k, k) for k in positive}), per_crop)
        if people is not None:
            people.append(person_matches(data, gallery, groups, h, query, pools, vectors, contexts.get(h)))
        if review is not None:
            add_matches(review, groups, vectors, local[index], cancelled)
        results.append(result)
    return results


def handle_batch(model, request, cancelled=lambda: False):
    from holdout_rules import is_hash
    from replay_eval import duplicate_groups, time_ns
    check_cancel(cancelled)
    identity = effective_feature_id(getattr(model, "models", None))
    if request["featureId"] != identity:
        raise ValueError("Shadow S36 feature identity mismatch")
    queries = request["queries"]
    if (not isinstance(request.get("cachedOnly"), bool) or not isinstance(queries, list)
            or not 1 <= len(queries) <= MAX_BATCH_QUERIES
            or any(not is_hash(q["hash"]) for q in queries)
            or len({q["assetId"] for q in queries}) != len(queries)):
        raise ValueError("Invalid shadow batch")
    snapshot = Path(request["snapshotPath"])
    if snapshot.stat().st_size > 32 * 1024 * 1024:
        raise ValueError("Shadow metadata exceeds budget")
    data = json.loads(snapshot.read_text(encoding="utf-8"))
    ids = [row["id"] for row in data["targets"]]
    if ids != request["targets"] or len(set(ids)) != len(ids) or not ids:
        raise ValueError("Shadow target roster mismatch")
    cache = S36FeatureCache(model.cache_root, implementation=identity, cleanup=False)
    resident = getattr(model, "shadow_features", None)
    if not isinstance(resident, GalleryFeatures) or resident.root != cache.root:
        resident = model.shadow_features = GalleryFeatures(cache)
    hashes = {row["asset_hash"] for row in data["references"]}
    hashes.update(row["asset_hash"] for row in data["decisions"])
    hashes.update(q["hash"] for q in queries)
    features = {}
    for h in sorted(hashes):
        check_cancel(cancelled)
        if is_hash(h):
            feature = resident.read(cache, h)
            if feature is not None:
                features[h] = feature
    if not request["cachedOnly"]:
        # Explicit history work may extract only its missing queries. References
        # and manual witnesses above remain cache reads, like the live path.
        for query in queries:
            check_cancel(cancelled)
            if query["hash"] not in features and "path" in query:
                extracted = extract_query(model, query, cancelled)
                if extracted is not None and not extracted.fallback:
                    extracted.vectors = unit(extracted.vectors)
                    features[query["hash"]] = extracted
    group_key = hashlib.sha256(json.dumps(data["images"], sort_keys=True).encode()).hexdigest()
    saved = getattr(model, "shadow_groups", None)
    if not isinstance(saved, tuple) or saved[0] != group_key:
        groups, _ = duplicate_groups(data["images"], cancelled=cancelled)
        model.shadow_groups = (group_key, groups)
    else:
        groups = saved[1]
    local, people = [], []
    heads, contexts = {}, {}
    gallery = provisional_gallery(model, cache, data, cancelled)
    if not request["cachedOnly"]:
        for q in queries:
            check_cancel(cancelled)
            query = features.get(q["hash"])
            context = {} if query is not None and len(query.boxes) > 1 else None
            heads[q["hash"]] = additional_vectors(model, q, query, cancelled, context)
            if context:
                # Do not retain decoded originals for the life of a batch.
                context["size"] = context.pop("image").size
                contexts[q["hash"]] = context
    scores = score_batch(data, features, [q["hash"] for q in queries],
                         time_ns(request["scoredAt"]), cancelled, groups, local, heads,
                         people, gallery, contexts)
    check_cancel(cancelled)
    return {"type": "s36_shadow_batch_result", "results": [
        {"type": "s36_shadow_result", "assetId": q["assetId"], "contentHash": q["hash"],
         "featureId": identity, "queryAvailable": q["hash"] in features, "scores": value,
         "localVisual": evidence, "people": matches,
         "provisional": provisional_match(gallery, groups, q["hash"], features.get(q["hash"]), value)}
        for q, value, evidence, matches in zip(queries, scores, local, people)]}
