"""Character cutouts for the card pop-out layer (CARD-GACHA-001 slice 4).

A small NDJSON worker owned by the Rust app (`card_cutouts`), separate from `scan_worker.py`.
It loads the ToonOut BiRefNet model (`birefnet-toonout-fp16.onnx`, MIT) once and cuts one
library image at a time. The app supplies the model path and verifies its hash; this script
never downloads anything, never touches SQLite and only writes the output it was asked for.

Pipeline (validated against other models on 2026-10-15):
  input  [1,3,1024,1024] float32, plain resize (no aspect keep), /255, ImageNet normalisation
  output 'mask' [1,1,1024,1024], already a sigmoid, resized with Lanczos to the output size
  detail on a GPU the same model looks again at overlapping close-ups along the outline, which
         brings back fine hair and lines the reduced full view loses. A close-up counts only
         where it broadly agrees with the full view and never opens a hole inside the subject
  edge   foreground and background colours are grown from the sure areas around each edge pixel
         and unmixed there, so no halo of the old background remains; alpha is never changed
  fill   the RGB of fully transparent pixels is filled from nearby foreground so scaling and
         texture filtering never pull in a dark or white halo
  output at most 1100 px on the long edge, WebP with alpha (q 90), at most 2 MiB (PNG otherwise)

Requests (one JSON object per line on stdin):
  {"type":"cutout","id":"...","src":"<image path>","dstStem":"<output path without extension>"}
  {"type":"shutdown"}
Replies (one JSON object per line on stdout):
  {"type":"ready","provider":"DmlExecutionProvider","model":"toonout-3"}
  {"type":"result","id":"...","ok":true,"file":"...","contentType":"image/webp","sha256":"...",
   "sizeBytes":123,"width":800,"height":1100,"ms":1234}
  {"type":"result","id":"...","ok":false,"error":"..."}
"""
import argparse
import hashlib
import io
import json
import os
import sys
import time
from collections import deque
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter, ImageOps

MODEL_ID = "toonout-3"
SIZE = 1024
MEAN = np.array([0.485, 0.456, 0.406], dtype=np.float32)
STD = np.array([0.229, 0.224, 0.225], dtype=np.float32)
MAX_EDGE = 1100
MAX_BYTES = 2 * 1024 * 1024
WEBP_QUALITIES = (90, 82, 72)
WORK_EDGE = 1900       # long edge the outline is refined at, before scaling to MAX_EDGE
TILE_SHARE = 0.55      # close-up size as a share of the short edge
TILE_MIN = 512         # smaller close-ups only enlarge blur
SURE = 0.97            # coverage treated as pure foreground (1 - SURE: pure background)
FILL_STEPS = 12        # pixels transparent RGB is grown from the foreground
MIN_COMPONENT_RATIO = 0.12  # detached pieces smaller than this share of the main subject are dropped
MAX_OPAQUE_COVERAGE = 0.80  # above this, background removal effectively failed
MIN_OPAQUE_COVERAGE = 0.05  # below this, the subject was lost


class CutoutUnsuitableError(ValueError):
    """Raised when the model output is unsuitable for a card cutout (full-art fallback)."""


def load_rgb(path):
    """The image as RGB, upright; transparency is composited on white."""
    with Image.open(path) as source:
        image = ImageOps.exif_transpose(source)
        if image.mode in ("RGBA", "LA", "PA") or "transparency" in image.info:
            rgba = image.convert("RGBA")
            flat = Image.new("RGBA", rgba.size, (255, 255, 255, 255))
            flat.alpha_composite(rgba)
            return flat.convert("RGB")
        return image.convert("RGB")


def preprocess(image):
    """[1,3,1024,1024] float32 model input."""
    small = image.resize((SIZE, SIZE), Image.BILINEAR)
    array = np.asarray(small, dtype=np.float32) / 255.0
    array = (array - MEAN) / STD
    return np.ascontiguousarray(array.transpose(2, 0, 1)[None], dtype=np.float32)


def mask_to_alpha(mask, size):
    """The model's sigmoid mask as an 8-bit alpha plane of `size` (width, height)."""
    array = np.asarray(mask, dtype=np.float32)
    if array.shape != (1, 1, SIZE, SIZE) or not np.isfinite(array).all():
        raise ValueError("unexpected mask output")
    plane = Image.fromarray(np.clip(array[0, 0], 0.0, 1.0), mode="F")
    resized = np.asarray(plane.resize(size, Image.LANCZOS), dtype=np.float32)
    return (np.clip(resized, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)


def fit_size(size, limit=MAX_EDGE):
    width, height = size
    scale = min(1.0, limit / max(width, height))
    return max(1, round(width * scale)), max(1, round(height * scale))


def grow_colour(rgb, weight):
    """Spreads the colours where `weight` is 1 over the whole image, nearest detail first."""
    levels = [(rgb * weight[..., None], weight)]
    while max(levels[-1][1].shape) > 1:
        colour, known = levels[-1]
        size = ((known.shape[1] + 1) // 2, (known.shape[0] + 1) // 2)
        levels.append((resize_planes(colour, size, Image.BOX), resize_plane(known, size, Image.BOX)))
    colour, known = levels[-1]
    out = colour / max(float(known.max()), 1e-4)
    for colour, known in reversed(levels[:-1]):
        coarse = resize_planes(out, (known.shape[1], known.shape[0]), Image.BILINEAR)
        trust = np.clip(known * 4.0, 0.0, 1.0)[..., None]
        out = colour / np.maximum(known, 1e-4)[..., None] * trust + coarse * (1.0 - trust)
    return out


def resize_plane(plane, size, method):
    return np.asarray(Image.fromarray(plane.astype(np.float32)).resize(size, method), dtype=np.float32)


def resize_planes(planes, size, method):
    return np.dstack([resize_plane(planes[..., i], size, method) for i in range(planes.shape[2])])


def decontaminate(rgb, alpha):
    """Removes the background's colour from partly transparent pixels.

    Each pixel is I = a F + (1 - a) B. F and B start from the nearest sure colours and take the
    smallest correction that explains I. Opaque and fully transparent pixels are untouched and
    the alpha plane is not an output, so no pixel inside the mask can disappear.
    """
    coverage = alpha.astype(np.float32) / 255.0
    inside, outside = coverage >= SURE, coverage <= 1.0 - SURE
    band = (alpha > 0) & ~inside
    if not band.any() or not inside.any() or not outside.any():
        return rgb
    observed = rgb.astype(np.float32)
    foreground = grow_colour(observed, inside.astype(np.float32))[band]
    background = grow_colour(observed, outside.astype(np.float32))[band]
    a = coverage[band][:, None]
    error = observed[band] - (a * foreground + (1.0 - a) * background)
    foreground += a * error / (a * a + (1.0 - a) ** 2 + 0.02)
    out = rgb.copy()
    out[band] = np.clip(foreground + 0.5, 0, 255).astype(np.uint8)
    return out


def tile_starts(length, tile):
    if length <= tile:
        return [0]
    count = int(np.ceil((length - tile) / (tile * 0.6)))
    return sorted({round((length - tile) * i / count) for i in range(count + 1)})


def refine(image, coarse, look):
    """`coarse` (H,W, 0..1) sharpened by close-ups. `look(crop)` returns the model's plane of a
    crop, or None to stop looking (the rest keeps the full view)."""
    width, height = image.size
    tile = min(max(TILE_MIN, round(min(width, height) * TILE_SHARE)), max(width, height))
    total, weight = np.zeros_like(coarse), np.zeros_like(coarse)
    ramp = np.clip(np.minimum(np.arange(tile) + 1, np.arange(tile)[::-1] + 1) / (tile * 0.2), 0.02, 1.0)
    window = np.outer(ramp, ramp).astype(np.float32)
    looking = True
    for y in tile_starts(height, tile):
        for x in tile_starts(width, tile):
            full = coarse[y:y + tile, x:x + tile]
            plane = full
            if looking and full.max() > 0.02 and full.min() < 0.98:
                close = look(image.crop((x, y, x + full.shape[1], y + full.shape[0])))
                if close is None:
                    looking = False
                else:
                    # A close-up does not see the whole subject; distrust it where it disagrees widely.
                    apart = Image.fromarray((np.abs(close - full) * 255.0).astype(np.uint8))
                    apart = np.asarray(apart.filter(ImageFilter.BoxBlur(max(4, tile // 60))), dtype=np.float32) / 255.0
                    trust = np.clip(1.6 - apart * 5.0, 0.0, 1.0)
                    plane = close * trust + full * (1.0 - trust)
            part = window[:full.shape[0], :full.shape[1]]
            total[y:y + tile, x:x + tile] += plane * part
            weight[y:y + tile, x:x + tile] += part
    refined = total / np.maximum(weight, 1e-6)
    reach = max(3, round(min(width, height) / 220))
    deep = Image.fromarray((coarse * 255.0).astype(np.uint8)).filter(ImageFilter.MinFilter(2 * reach + 1))
    deep = np.asarray(deep.filter(ImageFilter.GaussianBlur(reach / 2)), dtype=np.float32) / 255.0
    return np.maximum(refined, coarse * np.clip((deep - 0.6) / 0.3, 0.0, 1.0))


def fill_transparent(rgb, alpha, steps=FILL_STEPS):
    """Grows foreground colour into fully transparent pixels (the alpha stays 0 there)."""
    known = alpha > 0
    if not known.any() or known.all():
        return rgb
    colour = rgb.astype(np.float32)
    weight = known.astype(np.float32)
    colour *= weight[..., None]
    mean = colour[known].mean(axis=0)
    for _ in range(steps):
        pending = weight == 0
        if not pending.any():
            break
        padded_w = np.pad(weight, 1)
        padded_c = np.pad(colour, ((1, 1), (1, 1), (0, 0)))
        total_w = np.zeros_like(weight)
        total_c = np.zeros_like(colour)
        for dy in (0, 1, 2):
            for dx in (0, 1, 2):
                if dy == 1 and dx == 1:
                    continue
                total_w += padded_w[dy:dy + weight.shape[0], dx:dx + weight.shape[1]]
                total_c += padded_c[dy:dy + weight.shape[0], dx:dx + weight.shape[1]]
        grow = pending & (total_w > 0)
        if not grow.any():
            break
        colour[grow] = total_c[grow] / total_w[grow][:, None]
        weight[grow] = 1.0
    colour[weight == 0] = mean
    out = rgb.copy()
    transparent = alpha == 0
    out[transparent] = np.clip(colour[transparent] + 0.5, 0, 255).astype(np.uint8)
    return out


def encode(rgba):
    """(bytes, content type, extension) of the smallest acceptable file at most MAX_BYTES."""
    image = rgba
    for _ in range(4):
        for quality in WEBP_QUALITIES:
            buffer = io.BytesIO()
            image.save(buffer, "WEBP", quality=quality, method=4, exact=True)
            if buffer.tell() <= MAX_BYTES:
                return buffer.getvalue(), "image/webp", "webp"
        buffer = io.BytesIO()
        image.save(buffer, "PNG", optimize=True)
        if buffer.tell() <= MAX_BYTES:
            return buffer.getvalue(), "image/png", "png"
        image = image.resize(fit_size(image.size, round(max(image.size) * 0.85)), Image.LANCZOS)
    raise ValueError("cutout does not fit in 2 MiB")


def clean_fragments(alpha):
    """Drops small detached islands (text lettering, speech bubbles, specks) outside the main subject."""
    height, width = alpha.shape
    if height < 8 or width < 8:
        return alpha
    step = max(1, max(height, width) // 256)
    small = alpha[::step, ::step] > 128
    sh, sw = small.shape
    labels = np.zeros((sh, sw), dtype=np.int32)
    sizes = [0]
    current = 0
    for y in range(sh):
        for x in range(sw):
            if small[y, x] and labels[y, x] == 0:
                current += 1
                queue = deque([(y, x)])
                labels[y, x] = current
                count = 0
                while queue:
                    cy, cx = queue.popleft()
                    count += 1
                    for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                        ny, nx = cy + dy, cx + dx
                        if 0 <= ny < sh and 0 <= nx < sw and small[ny, nx] and labels[ny, nx] == 0:
                            labels[ny, nx] = current
                            queue.append((ny, nx))
                sizes.append(count)
    if current <= 1:
        return alpha
    largest = max(sizes[1:])
    threshold = max(4, int(largest * MIN_COMPONENT_RATIO))
    keep_ids = {idx for idx in range(1, current + 1) if sizes[idx] >= threshold}
    if len(keep_ids) == current:
        return alpha
    keep_small = np.isin(labels, list(keep_ids)).astype(np.uint8) * 255
    # Dilate slightly at low-res before upsampling so genuine soft anti-aliased hair edges stay intact.
    keep_img = Image.fromarray(keep_small, mode="L").filter(ImageFilter.MaxFilter(5))
    keep_full = np.asarray(keep_img.resize((width, height), Image.BILINEAR), dtype=np.float32) / 255.0
    return np.clip(alpha.astype(np.float32) * keep_full + 0.5, 0, 255).astype(np.uint8)


def assess_quality(alpha):
    """Returns (usable, reason) for whether an alpha mask is a genuine cutout."""
    mask = alpha > 128
    coverage = float(mask.mean())
    if coverage < MIN_OPAQUE_COVERAGE:
        return False, "empty_cutout"
    height, width = alpha.shape
    band = max(1, min(4, round(min(height, width) * 0.015)))
    top = float(mask[:band, :].mean())
    bottom = float(mask[-band:, :].mean())
    left = float(mask[:, :band].mean())
    right = float(mask[:, -band:].mean())
    blocked = sum(1 for edge in (top, bottom, left, right) if edge > 0.65)
    if coverage > MAX_OPAQUE_COVERAGE or blocked >= 3 or (coverage > 0.68 and blocked >= 2 and top > 0.45):
        return False, "background_not_removed"
    return True, None


def compose(image, mask, limit=MAX_EDGE, validate=True, look=None):
    """Final RGBA cutout of `image` (RGB) from the model's `mask`. `look` adds close-ups."""
    def checked(alpha):
        alpha = clean_fragments(alpha)
        if validate:
            usable, reason = assess_quality(alpha)
            if not usable:
                raise CutoutUnsuitableError(reason)
        return alpha

    size = fit_size(image.size, max(limit, WORK_EDGE) if look else limit)
    resized = image if size == image.size else image.resize(size, Image.LANCZOS)
    alpha = checked(mask_to_alpha(mask, size))
    if look:
        coarse = np.asarray(mask_to_alpha(mask, size), dtype=np.float32) / 255.0
        alpha = checked((refine(resized, coarse, look) * 255.0 + 0.5).astype(np.uint8))
    rgb = np.asarray(resized, dtype=np.uint8)
    rgb = fill_transparent(decontaminate(rgb, alpha), alpha)
    out = Image.fromarray(np.dstack([rgb, alpha]), mode="RGBA")
    final = fit_size(image.size, limit)
    if final == size:
        return out
    # Pillow scales RGBA premultiplied, which drops the colour under alpha 0: fill it again.
    small = np.asarray(out.resize(final, Image.LANCZOS), dtype=np.uint8)
    return Image.fromarray(np.dstack([fill_transparent(small[..., :3], small[..., 3]), small[..., 3]]), mode="RGBA")


def create_session(model, provider="auto"):
    """(session, provider name). DirectML first when asked and available, otherwise CPU."""
    import onnxruntime as ort

    ort.set_default_logger_severity(3)

    def options(threads):
        value = ort.SessionOptions()
        value.log_severity_level = 3
        value.enable_mem_pattern = False
        value.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
        if threads:
            value.intra_op_num_threads = threads
        return value

    if provider in ("auto", "dml") and "DmlExecutionProvider" in ort.get_available_providers():
        try:
            session = ort.InferenceSession(str(model), sess_options=options(0),
                                           providers=["DmlExecutionProvider", "CPUExecutionProvider"])
            # ORT can silently retry with CPU after a provider initialization failure.
            if "DmlExecutionProvider" in session.get_providers():
                return session, "DmlExecutionProvider"
        except Exception as error:  # noqa: BLE001 - any provider failure falls back to CPU
            print(f"DirectML unavailable; using CPU: {error}", file=sys.stderr, flush=True)
    threads = max(2, min(6, (os.cpu_count() or 4) // 2))
    session = ort.InferenceSession(str(model), sess_options=options(threads),
                                   providers=["CPUExecutionProvider"])
    return session, "CPUExecutionProvider"


class Cutter:
    def __init__(self, model, provider="auto", session=None, provider_name=None):
        self.model = model
        self.preference = provider
        if session is None:
            session, provider_name = create_session(model, provider)
        self.session, self.provider = session, provider_name or "CPUExecutionProvider"
        self.input_name = self.session.get_inputs()[0].name
        self.output_name = self.session.get_outputs()[0].name

    def predict(self, image):
        blob = preprocess(image)
        try:
            return self.session.run([self.output_name], {self.input_name: blob})[0]
        except Exception:
            if self.provider == "CPUExecutionProvider" or self.model is None:
                raise
            # A GPU-only failure on one image must not stop the queue: retry once on the CPU.
            self.session, self.provider = create_session(self.model, "cpu")
            return self.session.run([self.output_name], {self.input_name: blob})[0]

    def look(self, crop):
        """The model's plane of a close-up; None once only the CPU is left (minutes per image)."""
        if self.provider == "CPUExecutionProvider":
            return None
        return mask_to_alpha(self.predict(crop), crop.size).astype(np.float32) / 255.0

    def cut(self, src, dst_stem):
        started = time.perf_counter()
        image = load_rgb(src)
        mask = self.predict(image)
        rgba = compose(image, mask, look=None if self.provider == "CPUExecutionProvider" else self.look)
        data, content_type, extension = encode(rgba)
        final = Path(f"{dst_stem}.{extension}")
        final.parent.mkdir(parents=True, exist_ok=True)
        temporary = final.with_name(final.name + ".part")
        temporary.write_bytes(data)
        os.replace(temporary, final)
        return {"file": str(final), "contentType": content_type,
                "sha256": hashlib.sha256(data).hexdigest(), "sizeBytes": len(data),
                "width": rgba.width, "height": rgba.height,
                "ms": round((time.perf_counter() - started) * 1000)}


def handle(cutter, request):
    """One request to one reply; a failed image never raises."""
    if request.get("type") != "cutout":
        return {"type": "result", "id": request.get("id"), "ok": False, "error": "unknown request"}
    try:
        result = cutter.cut(request["src"], request["dstStem"])
        return {"type": "result", "id": request.get("id"), "ok": True, **result}
    except CutoutUnsuitableError as error:
        return {"type": "result", "id": request.get("id"), "ok": False, "skipped": True,
                "error": str(error)[:300]}
    except Exception as error:  # noqa: BLE001 - reported to the owner, which decides to retry
        return {"type": "result", "id": request.get("id"), "ok": False,
                "error": f"{type(error).__name__}: {error}"[:300]}


def emit(value):
    sys.stdout.write(json.dumps(value, ensure_ascii=False, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def serve(cutter, lines=None):
    emit({"type": "ready", "provider": cutter.provider, "model": MODEL_ID})
    for line in lines if lines is not None else sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except ValueError:
            emit({"type": "result", "id": None, "ok": False, "error": "invalid request"})
            continue
        if request.get("type") == "shutdown":
            return
        emit(handle(cutter, request))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--model", required=True, type=Path)
    parser.add_argument("--provider", choices=("auto", "dml", "cpu"), default="auto")
    parser.add_argument("--once", nargs=2, metavar=("SRC", "DST_STEM"),
                        help="cut one image and print the result instead of serving stdin")
    args = parser.parse_args(argv)
    cutter = Cutter(args.model, args.provider)
    if args.once:
        emit({"type": "ready", "provider": cutter.provider, "model": MODEL_ID})
        emit(handle(cutter, {"type": "cutout", "id": "once", "src": args.once[0], "dstStem": args.once[1]}))
        return 0
    serve(cutter)
    return 0


if __name__ == "__main__":
    sys.exit(main())
