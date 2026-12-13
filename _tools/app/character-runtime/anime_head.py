"""Optional Anime Head v2.0 second pass for S36 review only."""
from pathlib import Path
import sys

import numpy as np
from PIL import Image

from runtime import rgb, sha256
from local_identity import gallery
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


def additional_vectors(model, request, body, cancelled):
    """Never replace canonical boxes or persist alternative vectors in the feature cache."""
    if (body is None or body.fallback or len(body.boxes) != 1 or request.get("cachedOnly")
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
        if len(heads) < 2 or cancelled():
            return None
        boxes = [_shoulders(b, image.size) for b in heads]
        feature = model.encoder_for().extract(path, request["hash"], boxes)
        return unit(feature.vectors)
    except Exception as error:
        # A missing or unavailable optional detector must not take down ordinary scoring.
        if not getattr(model, "head_warning", False):
            print(f"Anime Head unavailable: {type(error).__name__}", file=sys.stderr, flush=True)
            model.head_warning = True
        return None



def add_matches(replay, h, heads, evidence, cancelled):
    """At most one uncontested target per head and one review row per target."""
    if heads is None or not evidence:
        return
    group = replay.groups.get(h, h)
    choices = [[] for _ in heads]
    for target in evidence:
        if cancelled():
            raise ValueError("Shadow scoring preempted")
        positive, _ = gallery(replay.state[target], replay.features, replay.groups)
        pool = [v for k, v in positive.items() if k != group]
        if len(pool) < 3:
            continue
        for row, score in zip(choices, knn(heads, np.stack(pool))):
            row.append((float(score), target))
    for candidates in choices:
        if not candidates:
            continue
        candidates.sort()
        distance, target = candidates[0]
        if not 0 <= distance <= .16 or (len(candidates) > 1 and candidates[1][0] - distance < .02):
            continue
        item = evidence[target]
        item["headDistance"] = min(distance, item.get("headDistance", 1.))
