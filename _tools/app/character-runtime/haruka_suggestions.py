"""Read-only work and name suggestions for the inspector and visual discovery."""
import argparse
import json
from pathlib import Path
import sys
from types import SimpleNamespace

import numpy as np

import haruka_review as haruka

# Copyright indices from KaraKaraWitch/haruka-tagger, Apache-2.0, revision
# a65f3de8a32da3a40eec6b41bd45b47ad1a1e7be. Same row IDs as haruka-tags.json.
WORKS = "3f62a1e5761efd0240863fcb4aa332cbcbe7fb0865245afd0d3c944924f0d71d"
GENERIC = {"original", "real_life", "indie_virtual_youtuber", "virtual_youtuber"}
WORK_ONLY_MIN = .60
# Only collapse known parent/child tags. Never infer a family from a substring.
FAMILIES = {
    "idolmaster_cinderella_girls": "idolmaster", "gakuen_idolmaster": "idolmaster",
    "idolmaster_shiny_colors": "idolmaster", "honkai:_star_rail": "honkai_(series)",
    "honkai_impact_3rd": "honkai_(series)", "fate/grand_order": "fate_(series)",
    "steel_ball_run": "jojo_no_kimyou_na_bouken", "stardust_crusaders": "jojo_no_kimyou_na_bouken",
    "harry_potter_(series)": "wizarding_world", "ssss.gridman": "gridman_universe",
    "ssss.dynazenon": "gridman_universe", "brown_dust_2": "brown_dust_(series)",
    "brown_dust": "brown_dust_(series)", "baldur's_gate_3": "baldur's_gate",
    "eternal_return:_black_survival": "black_survival",
}


def families(scores):
    result = {}
    for tag, score in scores.items():
        key = FAMILIES.get(tag, tag)
        result[key] = max(result.get(key, 0), score)
    return result


def top(scores):
    return max(scores.items(), key=lambda x: x[1], default=(None, 0.0))


def suggest(pixai, haruka_scores):
    """Only compare original-image winners. Never promote an unrelated runner-up."""
    works = families(haruka_scores["copyright"])
    work, score = top(works)
    original = families(pixai["copyright"])
    if original.pop("original", 0) >= .85:
        return None
    other, confidence = top(original)
    name, strength = top(haruka_scores["character"])
    pix_name, pix_strength = top(pixai["character"])
    if not work or work in GENERIC or score < .50:
        return None
    if other != work and confidence >= .50:
        return None
    if any(t != work and s >= .85 for t, s in original.items()):
        return None
    agreed = other == work and confidence >= .50
    name_agreed = name == pix_name and pix_strength >= .50
    if (strength < (.55 if name_agreed else .85)
            or (not name_agreed and pix_strength >= .50)
            or any(t != name and s >= strength - .15 for t, s in haruka_scores["character"].items())
            or any(t != name and s >= .85 for t, s in pixai["character"].items())):
        name = None
    # A qualified tag can resolve two similar works. A conflicting character
    # vote must not disambiguate them. Multiple names may still support a work.
    qualified = name and name.endswith("_(" + work + ")") and strength >= .95
    if any(t != work and s >= score - .10 for t, s in works.items()) and not qualified:
        return None
    if not agreed and (score < .90 or strength < .85 or (pix_strength >= .50 and not name_agreed)):
        return None
    if not name and score < WORK_ONLY_MIN:
        return None
    return {"work": work, "character": name, "agreement": agreed,
            "workOnlyEligible": score >= WORK_ONLY_MIN,
            "nameAgreement": bool(name and name_agreed)}


def consensus(hints):
    # A group needs a majority of the selected examples. A conflicting strong
    # candidate blocks the corresponding field even if outvoted.
    present = [hint for hint in hints if hint]
    if len(present) * 2 <= len(hints) or len({h["work"] for h in present}) != 1:
        return None
    named = [h for h in present if h["character"]]
    name = None
    if len(named) * 2 > len(hints) and len({h["character"] for h in named}) == 1:
        name = named[0]["character"]
    # If names disagree or the app hides one, the work needs its own majority.
    work_only = sum(h["workOnlyEligible"] for h in present) * 2 > len(hints)
    if not name and not work_only:
        return None
    return {"work": present[0]["work"], "character": name,
            "workOnlyEligible": work_only,
            "agreement": all(h["agreement"] for h in present),
            "nameAgreement": bool(name and all(h["nameAgreement"] for h in named))}


def infer(model, path, indices):
    return top_scores(haruka._infer(model, path), indices)


def top_scores(logits, indices):
    scores = {}
    for category, (tags, positions) in indices.items():
        values = logits[positions]
        # Several copyright tags may resolve to a single family.
        order = np.argsort(-values, kind="stable")[:10 if category == "copyright" else 2]
        prob = 1 / (1 + np.exp(-np.clip(values[order], -75, 75)))
        scores[category] = {tags[i]: float(p) for i, p in zip(order, prob)}
    return scores


def load_indices(model):
    indices = {}
    for category, filename, digest in [
            ("copyright", "haruka-works.json", WORKS),
            ("character", "haruka-tags.json", haruka.TAGS)]:
        tags = json.loads(haruka._resource(model, filename, digest).read_bytes())
        indices[category] = (list(tags), np.asarray(list(tags.values()), dtype=np.int64))
    return indices


def score_file(cache, key):
    file = cache / "haruka-discovery-v1" / key[:2] / (key + ".json")
    if any(p.is_symlink() for p in (file, *file.parents)):
        raise ValueError("Unsafe score cache")
    return file


def cached_scores(file, key, vocabulary):
    try:
        data = json.loads(file.read_bytes())
        if data["hash"] == key and all(
                isinstance(data[c], dict) and len(data[c]) == limit and
                data[c].keys() <= vocabulary[c] and
                all(type(n) in (int, float) and 0 <= n <= 1 for n in data[c].values())
                for c, limit in (("copyright", 10), ("character", 2))):
            return data
    except (OSError, ValueError, TypeError, KeyError):
        pass
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--cache", type=Path)
    args, _ = parser.parse_known_args()
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    request = json.loads(sys.stdin.readline())
    rows = request["rows"]
    if not 1 <= len(rows) <= 3:
        raise ValueError("Unexpected sample size")
    # Do not initialize an S36 session for an explicit Haruka query.
    model = SimpleNamespace(models=args.models)
    indices = load_indices(model)
    vocabulary = {c: set(tags) for c, (tags, _) in indices.items()}
    hints = []
    for row in rows:
        path = Path(row["path"])
        scores = None
        if args.cache:
            key = haruka.sha256(path)
            scores = cached_scores(score_file(args.cache, key), key, vocabulary)
        hints.append(suggest(row["pixai"], scores or infer(model, path, indices)))
    print(json.dumps({"hint": consensus(hints)}), flush=True)


if __name__ == "__main__":
    main()
