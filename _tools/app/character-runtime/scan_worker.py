"""Private native scan protocol. Source paths are resolved by the Rust owner."""
import argparse
import json
import os
from pathlib import Path
import queue
import sys
import threading

from PIL import Image, PngImagePlugin

from reference_regions import compare_bound, compare_bound_delta, inspect_references, resolve_references
from reference_curation import curate_references
from runtime import rgb
from feature_cache import ReferenceBundles, FeatureCache, runtime_fingerprint
from runtime import BASELINE, FINGERPRINT, Runtime


MAX_REQUEST_BYTES = 128 * 1024


def image_size(path: Path) -> tuple[int, int]:
    """Return the first frame's EXIF-oriented size without decoding pixels.

    Falls back to the full decode (the previous behaviour) if the header path fails on an unusual file."""
    try:
        return _header_size(path)
    except Exception:
        return rgb(path).size


def _header_size(path: Path) -> tuple[int, int]:
    with Image.open(path) as source:
        source.seek(0)
        if source.format == "PNG":
            # PNG getexif() otherwise calls load() when EXIF is absent. Metadata
            # can also follow IDAT; use Pillow's chunk readers, skipping pixels.
            source.fp.seek(8)
            chunks = PngImagePlugin.PngStream(source.fp)
            seen_pixels = False
            while True:
                cid, pos, length = chunks.read()
                if cid == b"IEND" or (cid == b"fcTL" and seen_pixels):
                    break
                if cid in (b"eXIf", b"tEXt", b"zTXt", b"iTXt"):
                    chunks.call(cid, pos, length)
                if cid in (b"IDAT", b"fdAT"):
                    seen_pixels = True
                source.fp.seek(pos + length + 4)
            source.info.update(chunks.im_info)
            chunks.close()
            source.info.setdefault("exif", None)
        width, height = source.size
        if source.getexif().get(0x0112) in (5, 6, 7, 8):
            return height, width
        return width, height


def emit(value):
    print(json.dumps(value, ensure_ascii=False, allow_nan=False), flush=True)


def read_requests(inbox, shadow_cancel):
    # The native owner keeps stdin open for the entire session. EOF is ownership
    # loss/cancellation, including a crashed parent, even while ONNX is running.
    while True:
        line = sys.stdin.readline(MAX_REQUEST_BYTES + 1)
        if not line:
            os._exit(0)
        if len(line.encode("utf-8")) > MAX_REQUEST_BYTES or not line.endswith("\n"):
            os._exit(2)
        try:
            kind = json.loads(line).get("type")
        except (ValueError, AttributeError):
            kind = None
        if kind == "s36_shadow_cancel":
            shadow_cancel.set()
            continue
        if kind == "s36_shadow":
            shadow_cancel.clear()
        inbox.put(line)


def runtime_arguments(argv=None):
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--cache", type=Path, required=True)
    parser.add_argument("--gpu", action="store_true", help="Use DirectML when available")
    # Optional per-series learning on the same encoder.
    parser.add_argument("--augmentation-model", type=Path)
    parser.add_argument("--s36-intra-threads", type=int, choices=(2, 4), default=2)
    parser.add_argument("--s36-inter-threads", type=int, choices=(1,), default=1)
    parser.add_argument("--reference-cache-bytes", type=int,
                        choices=(64 * 1024 * 1024, 128 * 1024 * 1024), default=64 * 1024 * 1024)
    return parser.parse_args(argv)


class CosineMetric:
    def run(self, outputs, inputs):
        from s36_scoring import unit, distance
        rows = unit(inputs["input"])
        return [distance(rows, rows)]


class S36Runtime(Runtime):
    def __init__(self, encoder):
        self.encoder = encoder
        self.metric = CosineMetric()
        self.max_metric_vectors = 0

    def extract(self, path):
        return self.encoder.extract(path)


class PrimaryCache(FeatureCache):
    """Use the same validated S36 entries for reference selection and learning."""
    def __init__(self, root, engine, models):
        from character_augmentation import S36FeatureCache
        self.store = S36FeatureCache(root, models=models)
        self.root, self.engine = self.store.root, engine
        self.legacy_roots = []
        self.hits = self.misses = 0

    def _read(self, path, digest):
        from s36_shadow import cached_feature
        return cached_feature(self.store, digest, allow_fallback=True)

    def _write(self, destination, feature):
        self.store.write(feature)


def configured_encoder(args):
    from character_encoder import SmallEncoder
    factory = SmallEncoder
    if args.gpu:
        from gpu_providers import create_encoder
        from functools import partial
        factory = partial(create_encoder, gpu=True)
    return factory(args.augmentation_model, args.models / "character-detector.onnx",
                        intra_threads=args.s36_intra_threads, inter_threads=args.s36_inter_threads)


def main():
    args = runtime_arguments()
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    inbox = queue.Queue(maxsize=1)
    shadow_cancel = threading.Event()
    threading.Thread(target=read_requests, args=(inbox, shadow_cancel), daemon=True).start()
    try:
        # The reference crop contract stays stable. Never read legacy feature vectors.
        primary = args.augmentation_model or args.models / "augmentation" / "model_feat.onnx"
        encoder = configured_encoder(argparse.Namespace(**{**vars(args), "augmentation_model": primary}))
        engine = S36Runtime(encoder)
        cache = PrimaryCache(args.cache, engine, args.models)
        fingerprint = runtime_fingerprint()
    except Exception as error:
        emit({"type": "startup_error", "error": str(error)})
        return 1
    # Imported lazily and only on an explicit opt-in, so a disabled or broken
    # augmentation never affects startup. No event is ever emitted before ready.
    augmenter = None
    augmentation_available = False
    if args.augmentation_model is not None:
        try:
            import character_augmentation
            augmenter, _ = character_augmentation.augmenter(args.models, args.augmentation_model,
                                                            args.cache, engine, cache,
                                                            encoder_factory=lambda: encoder)
            augmentation_available = augmenter is not None
            if augmenter is None:
                augmenter = character_augmentation.Unavailable("model_unavailable")
        except Exception:
            augmenter = None
    shadow_feature_id = None
    if augmentation_available:
        try:
            from character_encoder import effective_feature_id
            shadow_feature_id = effective_feature_id(args.models)
        except Exception:
            pass
    emit({"type": "ready", "baselineFingerprint": FINGERPRINT,
          "visualModel": "s36", "runtimeFingerprint": fingerprint, "augmentationAvailable": augmentation_available,
          "s36FeatureId": shadow_feature_id})
    timings = None
    if os.environ.get("LAKOMICS_CHARACTER_PROFILE") == "1":
        import feature_cache, runtime
        from profiling import Timings, instrument
        timings = Timings()
        instrument(engine, feature_cache, runtime, timings)
        cache.extract = timings.wrap("cache_extract_total", cache.extract)
    refs = None
    projected = None
    selections = []
    bundles = ReferenceBundles(cache, max_bytes=args.reference_cache_bytes)
    resident = None
    resident_path = None
    while True:
        line = inbox.get()
        request = {}
        try:
            request = json.loads(line)
            if request["type"] == "prepare":
                refs = None
                projected = None
                items = request["references"]
                if not 5 <= len(items) <= 25 or len({i["hash"] for i in items}) != len(items):
                    raise ValueError("Five anchors and at most twenty distinct approved examples required")
                prepared = bundles.prepare(items)
                selections = [item.get("region") for item in items]
                projected = resolve_references(engine, prepared, selections)
                refs = prepared
                emit({"type": "prepared", "referenceHashes": [r.content_hash for r in refs],
                      "cacheHits": cache.hits, "extractions": cache.misses})
            elif request["type"] == "inspect_references":
                items = request["references"]
                if not 1 <= len(items) <= 25 or len({i["hash"] for i in items}) != len(items):
                    raise ValueError("Inspect one to twenty-five distinct references")
                inspected = bundles.prepare(items)
                result = inspect_references(engine, inspected, [i.get("region") for i in items])
                for item, row in zip(items, result):
                    row["assetId"] = item["assetId"]
                    row["width"], row["height"] = image_size(Path(item["path"]))
                emit({"type": "references_inspected", "items": result})
            elif request["type"] == "curate_references":
                result = curate_references(engine, cache, request["candidates"],
                                           request["anchors"], request["limit"])
                emit({"type": "references_curated", **result})
            elif request["type"] == "load_query":
                resident = None
                query = cache.extract(Path(request["path"]), request["hash"])
                resident = (request["assetId"], request["hash"], query)
                # Keep the resident source path so an augmentation query need not
                # re-derive it; the path is never part of a decision identity.
                resident_path = (request["assetId"], Path(request["path"]))
                emit({"type": "query_loaded", "assetId": request["assetId"],
                      "contentHash": query.content_hash, "cacheHits": cache.hits, "extractions": cache.misses})
            elif request["type"] == "compare_delta":
                if resident is None or resident[:2] != (request["assetId"], request["hash"]):
                    raise ValueError("Resident query identity mismatch")
                items = request["addedReferences"]
                if not 1 <= len(items) <= 20 or len({item["hash"] for item in items}) != len(items):
                    raise ValueError("One to twenty distinct added references required")
                added = bundles.prepare(items)
                if timings is None:
                    result = compare_bound_delta(engine, resident[2], request["oldEvidence"], added, [i.get("region") for i in items])
                else:
                    with timings.measure("comparison_total"):
                        result = compare_bound_delta(engine, resident[2], request["oldEvidence"], added, [i.get("region") for i in items])
                emit({"type": "result", "assetId": request["assetId"], **result,
                      "cacheHits": cache.hits, "extractions": cache.misses})
            elif request["type"] in ("query", "compare_query") and refs is not None:
                if request["type"] == "compare_query":
                    if resident is None or resident[:2] != (request["assetId"], request["hash"]):
                        raise ValueError("Resident query identity mismatch")
                    query = resident[2]
                else:
                    query = cache.extract(Path(request["path"]), request["hash"])
                if timings is None:
                    result = compare_bound(engine, query, refs, selections, projected)
                else:
                    with timings.measure("comparison_total"):
                        result = compare_bound(engine, query, refs, selections, projected)
                emit({"type": "result", "assetId": request["assetId"], **result,
                      "cacheHits": cache.hits, "extractions": cache.misses})
            elif request["type"] == "s36_shadow":
                try:
                    if not augmentation_available:
                        raise ValueError("S36 unavailable")
                    from s36_shadow import handle
                    emit(handle(augmenter, request, cancelled=shadow_cancel.is_set))
                except Exception as error:
                    emit({"type": "s36_shadow_unavailable", "reason": str(error)})
            elif request["type"] in ("augmentation_prepare", "augmentation_step", "augment_query"):
                # The resident query identity, never the caller bundle, is the source of truth.
                resident_binding = {}
                if resident is not None:
                    resident_binding[resident[0]] = (resident[1], resident[2].boxes, resident[2].fallback)
                if ("path" not in request and resident_path is not None
                        and request.get("assetId") == resident_path[0]):
                    request = {**request, "path": str(resident_path[1])}
                if augmenter is None:
                    emit({"type": "augmentation_unavailable",
                          "snapshotId": str(request.get("snapshotId", "")),
                          "reason": "runtime_unavailable"})
                else:
                    try:
                        emit(augmenter.handle(request, resident_binding))
                    except Exception as error:
                        # Optional failures never propagate; the baseline stays intact.
                        emit({"type": "augmentation_unavailable",
                              "snapshotId": str(request.get("snapshotId", "")), "reason": str(error)})
            else:
                raise ValueError("Prepare references before querying")
        except Exception as error:
            emit({"type": "asset_error" if request.get("type") == "query" else "request_error",
                  "assetId": request.get("assetId"), "error": str(error),
                  "cacheHits": cache.hits, "extractions": cache.misses})
        finally:
            if timings is not None:
                print(json.dumps({"characterProfile": timings.snapshot(), "operation": request.get("type"),
                                  "cacheHits": cache.hits, "extractions": cache.misses}), file=sys.stderr, flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
