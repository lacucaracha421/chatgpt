"""Character discovery pass. Cache model scores, never personal decisions or source paths."""
from collections import defaultdict
import json
import os
from pathlib import Path
from types import SimpleNamespace

import numpy as np

from haruka_suggestions import cached_scores, consensus, infer, load_indices, score_file, suggest
from holdout_rules import is_hash
from s36_scoring import distance


def combine(vectors, visual, hints):
    """Retain visual groups. Attach independent singles once by exact tag in this series."""
    groups = [list(g) for g in visual]
    used = {i for group in groups for i in group}
    details = []
    owners = {}
    for k, group in enumerate(groups):
        recommendation = consensus([hints[i] for i in group[:3]])
        tag = recommendation and recommendation["character"]
        votes = {hints[i]["character"] for i in group if hints[i] and hints[i]["character"]}
        if len(votes) == 1:
            # One strong witness can propose additional images, never name the whole
            # group on its own. Conflicting names prevent attachment.
            owners.setdefault(next(iter(votes)), k)
        elif len(votes) > 1:
            tag = None
        details.append(dict(tag=tag, named=False, extras=[], review=[]))

    buckets = defaultdict(list)
    for i, hint in enumerate(hints):
        if i not in used and hint and hint["character"]:
            buckets[hint["character"]].append(i)
    for tag, items in buckets.items():
        if tag in owners:
            k = owners[tag]
            take = min(200 - len(groups[k]), len(items))
            details[k]["extras"] = items[:take]
            groups[k].extend(items[:take])
            items = items[take:]
        for start in range(0, len(items), 200):
            part = items[start:start+200]
            if len(part) > 1:
                groups.append(part)
                details.append(dict(tag=tag, named=True, extras=[], review=[]))
    for group, detail in zip(groups, details):
        if len(group) < 3 or not (detail["named"] or detail["extras"]):
            continue
        d = distance(vectors[group], vectors[group])
        np.fill_diagonal(d, np.inf)
        # A warning is only a request to review, never a rejection.
        detail["review"] = [i for i, nearest in zip(group, d.min(axis=1)) if nearest > .20]
    return groups, details


def person_name(row, scores, blocked):
    # Another high-scoring person in the original image is not a rival in a crop.
    name, confidence = max(scores["character"].items(), key=lambda pair: pair[1])
    pixai = row["pixai"]
    if confidence < .85 or name in blocked or name in row["removed"]:
        return None
    support = pixai["character"].get(name, 0)
    hint = suggest(dict(pixai, character={name: support}), scores)
    if (hint and hint["character"] and hint["work"] not in row["removed"]
            and (hint["agreement"] or hint["nameAgreement"])):
        return name
    return None


class NamePass:
    def __init__(self, models, cache):
        self.model = SimpleNamespace(models=models, discovery=True)
        self.indices = load_indices(self.model)
        self.vocabulary = {c: set(tags) for c, (tags, _) in self.indices.items()}
        self.cache = cache

    def scores(self, key, path, box=None, crop_scores=None):
        if not is_hash(key):
            raise ValueError("Invalid asset digest")
        if box is not None:
            import hashlib
            key = hashlib.sha256(f"person-v1:{key}:{box}".encode()).hexdigest()
        file = score_file(self.cache, key)
        data = cached_scores(file, key, self.vocabulary)
        if data is not None:
            return data
        data = crop_scores() if crop_scores else infer(self.model, path, self.indices)
        try:
            file.parent.mkdir(parents=True, exist_ok=True)
            tmp = file.with_suffix(f".{os.getpid()}.tmp")
            with tmp.open("x", encoding="utf-8") as f:
                json.dump(dict(hash=key, **data), f)
            tmp.replace(file)
        except OSError:
            pass
        return data

    def people(self, key, row, blocked):
        """Keep only person-specific names supported by the original image."""
        from anime_head import _person_crop, _session, detect
        from haruka_suggestions import haruka, top_scores
        from runtime import rgb, sha256
        if not row or not is_hash(key):
            raise ValueError("Input unavailable")
        session = _session(self.model)
        if session is None:
            raise OSError("Head model unavailable")
        path = Path(row["path"])
        if sha256(path) != key:
            raise ValueError("Image changed")
        image = rgb(path)
        heads = detect(session, image)
        names = set()
        for head in heads:
            x, y, r, b = head
            if min(r-x, b-y) < 40 or (r-x)*(b-y) < .012 * image.width * image.height:
                continue
            box = _person_crop(head, heads, image.size)
            scores = self.scores(key, path, box, lambda: top_scores(
                haruka.infer_rgb(self.model, image.crop(box)), self.indices))
            name = person_name(row, scores, blocked)
            if name:
                names.add(name)
        return sorted(names)

    def classify(self, key, row, blocked):
        if not row:
            raise OSError("Input unavailable")
        scores = self.scores(key, Path(row["path"]))
        hint = suggest(row["pixai"], scores)
        if not hint or hint["work"] in row["removed"]:
            return None
        if hint["character"] in blocked or hint["character"] in row["removed"]:
            if not hint["workOnlyEligible"]:
                return None
            hint.update(character=None, nameAgreement=False)
        return hint
