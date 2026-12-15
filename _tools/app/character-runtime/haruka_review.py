"""Conditional name recovery. Never change S36 distances, crops or placement."""
import json
import math
from pathlib import Path
import sys

import numpy as np
from PIL import Image, ImageOps

from runtime import sha256

WEIGHTS = "b28b2297e3b17609ee4f1bb211f4f84906cfa9b35fad7f51a99bd492c774d2f5"
TAGS = "f05100fa595d51814e2a69e1ef965d5f494763a4c7ec3c47be9a635b6b658208"


def _resource(model, name, digest):
    roots = [Path(__file__).parent]
    if getattr(model, "models", None):
        roots.insert(0, Path(model.models) / "augmentation")
    for root in roots:
        path = root / name
        if path.is_file() and not path.is_symlink() and sha256(path) == digest:
            return path
    raise ValueError("Missing or unexpected " + name)


def confidence(p, s, gap, peer, contested):
    # L2 logistic fit on 4,528 manually judged pairs. Only linked names reach
    # this gate. This estimate controls the extra pass, never an acceptance.
    d = min(s, 0.42)
    logit = (0.735615 - 0.904246*d + 15.112213*max(0.16-d, 0)
             + 2.069189*min(0.20, max(-0.20, peer))
             + 20.912291*min(0.25, max(-0.25, gap or 0))
             - 0.716440*contested + 0.319246*(s == 1)
             + 5.665182*p - 0.047704*(p >= 0.85) + 0.485596*(p >= 0.30) - 2.309180)
    return 1 / (1 + math.exp(-logit))


def candidates(data, local):
    query = data["localQuery"]
    series = {t["id"]: t.get("series_id") for t in data["targets"]}
    for target, tags in query["names"].items():
        if target not in series or not tags:
            continue
        evidence = local.get(target, {})
        s = evidence.get("distance", 1.0)
        p = query["pixai"].get(target, 0.0)
        peer = min((v["distance"] for t, v in local.items()
                    if t != target and series.get(t) == series[target]), default=1.0) - s
        score = confidence(p, s, evidence.get("margin"), peer, evidence.get("contested", False))
        if score < 0.95 and (score >= 0.30 or (p < 0.30 and s <= 0.16)):
            yield target, tags


def _infer(model, path):
    with Image.open(path) as source:
        image = ImageOps.exif_transpose(source)
        if image.mode != "RGB":
            background = Image.new("RGBA", image.size, "white")
            background.alpha_composite(image.convert("RGBA"))
            image = background.convert("RGB")
        return infer_rgb(model, image)


def infer_rgb(model, image):
    if not hasattr(model, "haruka"):
        import onnxruntime as ort
        weights = _resource(model, "haruka.onnx", WEIGHTS)
        opts = ort.SessionOptions()
        opts.enable_mem_pattern = False
        opts.intra_op_num_threads = 3
        opts.add_session_config_entry("session.intra_op.allow_spinning", "0")
        providers = ["CPUExecutionProvider"]
        if ((hasattr(model, "encoder_for") and "DmlExecutionProvider" in model.encoder_for().feature.get_providers())
                or (getattr(model, "discovery", False) and "DmlExecutionProvider" in ort.get_available_providers())):
            providers.insert(0, "DmlExecutionProvider")
        model.haruka = ort.InferenceSession(str(weights), sess_options=opts, providers=providers)
    scale = 448 / max(image.size)
    w, h = [max(1, int(side*scale)) for side in image.size]
    canvas = Image.new("RGB", (448, 448), "white")
    canvas.paste(image.resize((w, h), Image.Resampling.BICUBIC), ((448-w)//2, (448-h)//2))
    x = np.asarray(canvas, np.float32) / 255
    x = (x - np.array([.485, .456, .406], np.float32)) / np.array([.229, .224, .225], np.float32)
    batch = np.ascontiguousarray(x.transpose(2, 0, 1)[None])
    logits = model.haruka.run(None, {model.haruka.get_inputs()[0].name: batch})[0]
    if logits.shape != (1, 98782) or not np.isfinite(logits).all():
        raise ValueError("Unexpected Haruka output")
    return logits[0]


def add_review(model, request, data, local, cancelled):
    if (request.get("cachedOnly") or request.get("mediaKind") != "image"
            or data.get("localQuery", {}).get("hash") != request["hash"]
            or cancelled() or getattr(model, "haruka_disabled", False)):
        return
    wanted = dict(candidates(data, local))
    if not wanted:
        return
    try:
        if not hasattr(model, "haruka_tags"):
            path = _resource(model, "haruka-tags.json", TAGS)
            model.haruka_tags = json.loads(path.read_bytes())
        indices = {t: [model.haruka_tags[name] for name in tags if name in model.haruka_tags]
                   for t, tags in wanted.items()}
        if not any(indices.values()) or cancelled():
            return
        source = Path(request["path"])
        logits = _infer(model, source)
        if cancelled() or sha256(source) != request["hash"]:
            return
        for target, ids in indices.items():
            if not ids:
                continue
            score = 1 / (1 + math.exp(-max(-40.0, float(max(logits[ids])))))
            if score >= 0.35:
                evidence = local.setdefault(target, dict(distance=1.0, crop=0, margin=None,
                    marginCrop=0, positiveGroups=0, negativeGroups=0, contested=False))
                evidence["harukaScore"] = score
    except Exception as error:
        # Do not retry loading broken optional resources on every asset.
        model.haruka_disabled = not hasattr(model, "haruka")
        print("Haruka review unavailable:", type(error).__name__, file=sys.stderr)
