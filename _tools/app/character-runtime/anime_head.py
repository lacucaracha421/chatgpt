"""Optional Anime Head v2.0 second pass for S36 review only."""
from pathlib import Path
import sys

import numpy as np
from PIL import Image

from runtime import rgb, sha256
from s36_scoring import knn, unit

MODEL = "head_detect_v2.0_m_yv11.onnx"
DIGEST = "1fbf4161be39b1cf9f7504a765441c03637236a8b7338578dd816ce6257e7a5e"


def _session(model):
    if hasattr(model, "head_detector"):
        return model.head_detector
    model.head_detector = None
    paths = [Path(__file__).with_name(MODEL)]
    if getattr(model, "models", None):
        paths.insert(0, Path(model.models) / "augmentation" / MODEL)
    path = next((p for p in paths if p.is_file() and not p.is_symlink()), None)
    if path is None:
        return None
    if sha256(path) != DIGEST:
        raise ValueError("Unexpected Anime Head model")
    import onnxruntime as ort
    opts = ort.SessionOptions()
    opts.enable_mem_pattern = False
    opts.intra_op_num_threads = 2
    opts.add_session_config_entry("session.intra_op.allow_spinning", "0")
    providers = ["CPUExecutionProvider"]
    if "DmlExecutionProvider" in model.encoder_for().feature.get_providers():
        providers.insert(0, "DmlExecutionProvider")
    model.head_detector = ort.InferenceSession(str(path), sess_options=opts, providers=providers)
    return model.head_detector


def _overlap(a, b):
    w = max(0, min(a[2], b[2]) - max(a[0], b[0]))
    h = max(0, min(a[3], b[3]) - max(a[1], b[1]))
    area_a = (a[2] - a[0]) * (a[3] - a[1])
    area_b = (b[2] - b[0]) * (b[3] - b[1])
    return w*h / max(1, area_a + area_b - w*h)


def detect(session, image):
    w, h = image.size
    scale = 640 / max(w, h)
    nw, nh = max(1, round(w*scale)), max(1, round(h*scale))
    left, top = (640-nw)//2, (640-nh)//2
    canvas = Image.new("RGB", (640, 640), (114, 114, 114))
    canvas.paste(image.resize((nw, nh), Image.Resampling.BILINEAR), (left, top))
    x = np.ascontiguousarray(np.asarray(canvas, dtype=np.float32).transpose(2, 0, 1)[None] / 255.)
    output = session.run(None, {"images": x})[0][0].T
    if not np.isfinite(output).all():
        raise ValueError("Invalid Anime Head output")
    found = []
    for cx, cy, bw, bh, _ in sorted(output[output[:, 4] >= .42].tolist(), key=lambda r: -r[4]):
        box = (max(0, round((cx-bw/2-left)*w/nw)), max(0, round((cy-bh/2-top)*h/nh)),
               min(w, round((cx+bw/2-left)*w/nw)), min(h, round((cy+bh/2-top)*h/nh)))
        if box[2] > box[0] and box[3] > box[1] and not any(_overlap(box, b) > .7 for b in found):
            found.append(box)
            if len(found) == 8:
                break
    return found


def _shoulders(box, size):
    x, y, r, b = box
    w, h = size
    d = max(r-x, b-y)
    cx, cy = (x+r)/2, (y+b)/2
    return (max(0, round(cx-.74*d)), max(0, round(cy-.65*d)),
            min(w, round(cx+.74*d)), min(h, round(cy+1.10*d)))


def _person_crop(box, heads, size):
    """Keep the head intact; trim context on sides occupied by another head."""
    x, y, right, bottom = box
    original = _shoulders(box, size)
    a, b, c, d = original
    for other in heads:
        if other == box or _overlap(original, other) < .10:
            continue
        left, top, r, s = other
        dx, dy = left + r - x - right, top + s - y - bottom
        if abs(dx) > abs(dy):
            if dx > 0:
                c = min(c, max(right, (right + left)//2))
            else:
                a = max(a, min(x, (x + r)//2))
        elif dy > 0:
            d = min(d, max(bottom, (bottom + top)//2))
        else:
            b = max(b, min(y, (y + s)//2))
    return a, b, c, d


def additional_vectors(model, request, body, cancelled):
    """Never replace canonical boxes or persist alternative vectors in the feature cache."""
    if (body is None or len(body.boxes) > 2 or request.get("cachedOnly")
            or request.get("mediaKind") != "image" or not request.get("path") or cancelled()):
        return None
    try:
        session = _session(model)
        if session is None or cancelled():
            return None
        path = Path(request["path"])
        if sha256(path) != request["hash"]:
            return None
        image = rgb(path)
        heads = detect(session, image)
        if cancelled() or (not body.fallback and len(heads) <= len(body.boxes)):
            return None
        if not heads:
            # Only a successful empty detection permits whole-image review.
            # None means the optional pass was unavailable or failed.
            return body.vectors[:0]
        boxes = [_person_crop(b, heads, image.size) for b in heads]
        feature = model.encoder_for().extract(path, request["hash"], boxes)
        return unit(feature.vectors)
    except Exception as error:
        # A missing or unavailable optional detector must not take down ordinary scoring.
        if not getattr(model, "head_warning", False):
            print(f"Anime Head unavailable: {type(error).__name__}", file=sys.stderr, flush=True)
            model.head_warning = True
        return None


def _resolve_shared_crop(vector, winner, rival):
    """Two names using the exact same witness cannot distinguish these people."""
    shared = {key for key in winner.keys() & rival.keys()
              if np.array_equal(winner[key], rival[key])}
    if not shared or min(len(winner), len(rival)) - len(shared) < 3:
        return None
    return tuple(float(knn(vector[None], np.stack([v for k, v in pool.items() if k not in shared]))[0])
                 for pool in (winner, rival))


def add_matches(positives, groups, vectors, evidence, cancelled, *, whole=False):
    """Rank the full roster before hiding decided pairs. Never promote a runner-up."""
    choices = [[] for _ in vectors]
    pools = {}
    for target, positive in positives.items():
        if cancelled():
            raise ValueError("Shadow scoring preempted")
        pool = {}
        for key, vector in positive.items():
            pool.setdefault(groups.get(key, key), vector)
        if not pool:
            continue
        pools[target] = pool
        for row, distance in zip(choices, knn(vectors, np.stack(list(pool.values())))):
            row.append((float(distance), target))

    field = "wholeDistance" if whole else "headDistance"
    for vector, row in zip(vectors, choices):
        if not row:
            continue
        row.sort()
        distance, target = row[0]
        support = len(pools[target])
        if support < 3 or not 0 <= distance <= .16:
            continue
        if len(row) < 2:
            if whole or distance > .12:
                continue
        elif row[1][0] - distance < .02:
            if whole:
                continue
            pair = _resolve_shared_crop(vector, pools[target], pools[row[1][1]])
            if pair is None:
                continue
            distance, rival = pair
            if len(row) > 2:
                rival = min(rival, row[2][0])
            if not 0 <= distance <= .16 or rival - distance < .02:
                continue
        # Preserve existing body and verification evidence. A head match by
        # itself has no body distance and cannot authorize publication.
        item = evidence.setdefault(target, {
            "distance": 1., "crop": 0, "marginCrop": 0, "positiveGroups": support,
            "negativeGroups": 0, "contested": False,
        })
        item[field] = min(distance, item.get(field, 1.))
