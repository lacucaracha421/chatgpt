import hashlib
import json
from pathlib import Path
from types import SimpleNamespace
import tempfile
import unittest
from unittest.mock import Mock, patch

import numpy as np

from character_augmentation import S36FeatureCache
from character_encoder import feature_id
from replay_eval import Features, Replay, duplicate_groups, time_ns
from s36_shadow import handle, score, score_batch, GalleryFeatures, MAX_BATCH_QUERIES
from holdout_rules import current_policy


def feature(h, *axes):
    vectors = np.zeros((len(axes), 768), dtype=np.float32)
    for i, axis in enumerate(axes):
        vectors[i, axis] = 1
    return Features(h, [(i*20, 0, i*20+16, 16) for i in range(len(axes))], vectors, False)


def dataset():
    return {"targets": [{"id": "t", "series_id": "s", "enabled": True}],
            "references": [{"target_id": "t", "asset_hash": "a"*64, "kind": "anchor"}],
            "regions": [], "decisions": [], "images": {}, "policy": current_policy()}


class ShadowTests(unittest.TestCase):
    def test_bound_people_in_shared_examples_are_scored_independently(self):
        from reference_regions import region_binding
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cache = S36FeatureCache(root, cleanup=False)
            refs = [feature(x * 64, 0, 1) for x in "abc"]
            query = feature("d" * 64, 0, 1, 0)
            for item in refs + [query]:
                cache.write(item)
            model = SimpleNamespace(cache_root=root)
            data = dataset()
            data.update(targets=[], references=[], provisional={
                "left": [region_binding(x, 0) for x in refs],
                "right": [region_binding(x, 1) for x in refs]})
            snapshot = root / "snapshot.json"
            snapshot.write_text(json.dumps(data))
            request = dict(featureId=feature_id(), targets=[], hash=query.content_hash, assetId="new",
                           cachedOnly=True, mediaKind="image", snapshotPath=str(snapshot),
                           scoredAt="2026-02-01T00:00:00Z")
            result = handle(model, request)
            self.assertEqual(result["scores"], {})
            self.assertEqual([(r["target"], r["crop"]) for r in result["people"]],
                             [("left", 0), ("right", 1)])
            # A stale box cannot silently switch the reference to the other person.
            for binding in data["provisional"]["left"]:
                binding["bounds"] = [1, 1, 2, 2]
            snapshot.write_text(json.dumps(data))
            self.assertEqual([r["target"] for r in handle(model, request)["people"]], ["right"])

    def test_manual_examples_only_suggest_distinct_unambiguous_single_people(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cache = S36FeatureCache(root, cleanup=False)
            a, b, c, q, group = (ch * 64 for ch in "abcde")
            for item in [feature(a, 0), feature(b, 1), feature(c, 1),
                         feature(q, 1), feature(group, 1, 2)]:
                cache.write(item)
            model = SimpleNamespace(cache_root=root)
            data = dataset()
            snapshot = root / "snapshot.json"
            request = dict(featureId=feature_id(), targets=["t"], hash=q, assetId="new",
                           cachedOnly=True, mediaKind="image", snapshotPath=str(snapshot),
                           scoredAt="2026-02-01T00:00:00Z")
            snapshot.write_text(json.dumps(data))
            original = handle(model, request)
            data["provisional"] = {"manual": [b]}
            snapshot.write_text(json.dumps(data))
            result = handle(model, request)
            self.assertEqual(original["scores"], result["scores"])
            self.assertEqual(result["provisional"], {"target": "manual", "hashes": [b]})
            batch = handle(model, dict(request, queries=[dict(hash=q, assetId="new"),
                                                        dict(hash=group, assetId="multi")]))
            self.assertEqual(batch["results"][0]["provisional"], result["provisional"])
            self.assertIsNone(batch["results"][1]["provisional"])
            self.assertIsNone(handle(model, dict(request, hash=b))["provisional"])
            data["provisional"]["rival"] = [c]
            snapshot.write_text(json.dumps(data))
            self.assertIsNone(handle(model, request)["provisional"])
            cache.write(feature("f" * 64, 1))
            data["provisional"] = {"manual": [b, c, "f" * 64]}
            snapshot.write_text(json.dumps(data))
            self.assertTrue(handle(model, request)["provisional"]["corroborated"])
            data.update(targets=[], references=[], provisional={"manual": [b]})
            snapshot.write_text(json.dumps(data))
            only = handle(model, dict(request, targets=[]))
            self.assertEqual(only["scores"], {})
            self.assertEqual(only["provisional"], result["provisional"])

    def test_import_checks_same_count_heads_but_skips_the_small_background_person(self):
        from PIL import Image
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "group.png"
            Image.new("RGB", (500, 300)).save(source)
            h = hashlib.sha256(source.read_bytes()).hexdigest()
            cache = S36FeatureCache(root, cleanup=False)
            group = feature(h, 0, 1, 2)
            group.boxes[:] = [(0, 0, 140, 300), (145, 0, 300, 290), (390, 0, 450, 80)]
            cache.write(group)
            data = dataset()
            data["targets"], data["references"] = [], []
            for axis, name in enumerate(["a", "b", "c"]):
                data["targets"].append(dict(id=name, series_id="s", revision=1))
                for j in range(3):
                    key = hashlib.sha256(f"{name}{j}".encode()).hexdigest()
                    cache.write(feature(key, axis))
                    data["decisions"].append(dict(sequence=axis*3+j+1, target_id=name,
                        asset_hash=key, decision="accepted", origin="manual", created_at="2026-01-01T00:00:00Z"))
            snapshot = root / "snapshot.json"
            snapshot.write_text(json.dumps(data))
            request = dict(hash=h, featureId=feature_id(), targets=["a", "b", "c"], assetId="group",
                mediaKind="image", path=str(source), snapshotPath=str(snapshot),
                scoredAt="2026-02-01T00:00:00Z", initialImport=True)
            boxes = [(0, 0, 120, 120), (150, 0, 260, 110), (400, 0, 445, 45)]
            encoder = Mock()
            encoder.extract.return_value = feature(h, 0, 1, 2)
            model = SimpleNamespace(cache_root=root, head_detector=object(), head_indices={},
                                    encoder_for=lambda: encoder)
            tags = [dict(copyright={"series": .95}, character={name: .98}) for name in ["alice", "bob"]]
            with patch("anime_head.detect", return_value=boxes), patch("haruka_review.infer_rgb"), \
                    patch("haruka_suggestions.top_scores", side_effect=tags):
                live = handle(model, request)
                history = handle(model, dict(request, initialImport=False))
            self.assertEqual(live["scores"], history["scores"])
            cached = handle(model, dict(request, cachedOnly=True, initialImport=False,
                                        queries=[dict(hash=h, assetId="group")]))["results"][0]
            self.assertEqual([(r["target"], r["crop"], r["revision"]) for r in live["people"]],
                             [("a", 0, 1), ("b", 1, 1)])
            self.assertEqual(cached["people"], live["people"])
            self.assertEqual(live["localVisual"]["a"]["headMatches"][0]["tag"], "alice")
            self.assertEqual(live["localVisual"]["b"]["headMatches"][0]["bounds"], boxes[1])
            self.assertNotIn("headMatches", live["localVisual"]["c"])
            self.assertNotIn("headMatches", history["localVisual"]["a"])

    def test_extra_head_splits_a_merged_body_without_cropping_the_neighbors_face(self):
        from anime_head import additional_vectors
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "source.png"
            path.write_bytes(b"source")
            h = hashlib.sha256(path.read_bytes()).hexdigest()
            encoder = Mock()
            encoder.extract.return_value = feature(h, 0, 1, 2)
            model = SimpleNamespace(head_detector=object(), encoder_for=lambda: encoder)
            request = {"hash": h, "path": str(path), "mediaKind": "image"}
            heads = [(20, 5, 60, 45), (20, 50, 60, 90), (90, 30, 120, 60)]
            with patch("anime_head.rgb", return_value=SimpleNamespace(size=(130, 100))), \
                    patch("anime_head.detect", return_value=heads):
                result = additional_vectors(model, request, feature(h, 0, 1), lambda: False)
            self.assertEqual(len(result), 3)
            upper, lower, _ = encoder.extract.call_args.args[2]
            self.assertLessEqual(upper[3], heads[1][1])
            self.assertGreaterEqual(upper[3], heads[0][3])
            self.assertLessEqual(lower[1], heads[1][1])

    def test_shared_witness_cannot_decide_between_two_similar_characters(self):
        from anime_head import add_matches
        query = feature("a"*64, 0).vectors
        def witness(distance):
            v = query[0].copy()
            v[0] = 1 - 2*distance
            v[1] = np.sqrt(1 - v[0]**2)
            return v
        # The same crop has two names. Its vote narrows the gap below 0.02.
        shared = witness(.05)
        pools = {name: {"shared": shared, **{str(i): witness(d) for i in range(3)}}
                 for name, d in (("first", .11), ("second", .137))}
        evidence = {}
        add_matches(pools, {}, query, evidence, lambda: False)
        self.assertEqual(set(evidence), {"first"})
        self.assertAlmostEqual(evidence["first"]["headDistance"], .11, places=5)

    def test_missing_body_recovers_heads_or_whole_frame_for_review_only(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / "image.png"
            path.write_bytes(b"source")
            h = hashlib.sha256(path.read_bytes()).hexdigest()
            cache = S36FeatureCache(root, cleanup=False)
            fallback = feature(h, 0)
            fallback.fallback, fallback.boxes = True, []
            cache.write(fallback)
            data = dataset()
            data["targets"].append({"id": "other", "series_id": "s", "enabled": True})
            data["references"] = []
            for i, c in enumerate("abcdef"):
                cache.write(feature(c*64, i//3))
                data["references"].append({"target_id": "t" if i < 3 else "other",
                                           "asset_hash": c*64, "kind": "anchor"})
            snapshot = root / "snapshot.json"
            snapshot.write_text(json.dumps(data))
            request = {"featureId": feature_id(), "targets": ["t", "other"],
                       "snapshotPath": str(snapshot), "assetId": "asset", "hash": h,
                       "path": str(path), "mediaKind": "image", "scoredAt": "2026-02-01T00:00:00Z"}
            encoder = Mock()
            encoder.extract.return_value = feature(h, 0, 1)
            model = SimpleNamespace(cache_root=root, head_detector=object(),
                                    encoder_for=Mock(return_value=encoder))
            boxes = [(5, 5, 25, 25), (50, 5, 70, 25)]
            with patch("anime_head.rgb", return_value=SimpleNamespace(size=(80, 60))), \
                    patch("anime_head.detect", side_effect=[boxes, []]):
                heads = handle(model, request)
                whole = handle(model, request)
            self.assertEqual({t: v["headDistance"] for t, v in heads["localVisual"].items()},
                             {"t": 0., "other": 0.})
            self.assertEqual(set(whole["localVisual"]), {"t"})
            self.assertEqual(whole["localVisual"]["t"]["wholeDistance"], 0.)
            for response in (heads, whole):
                self.assertFalse(response["queryAvailable"])
                self.assertEqual(response["scores"], {"t": None, "other": None})
                self.assertEqual(response["crops"], {})
            encoder.extract.assert_called_once()
            model.head_detector = None
            self.assertEqual(handle(model, request)["localVisual"], {})

    def test_two_heads_add_review_evidence_without_replacing_body_or_publication_scores(self):
        data = dataset()
        data["targets"].append({"id": "other", "series_id": "s", "enabled": True})
        images = {}
        for i, c in enumerate("abcdef"):
            images[c*64] = feature(c*64, i//3)
            data["decisions"].append({
                "target_id": "t" if i < 3 else "other", "asset_hash": c*64,
                "origin": "manual", "sequence": i+1, "decision": "accepted",
                "created_at": "2026-01-01T00:00:00Z",
            })
        h = "7"*64
        images[h] = feature(h, 0)
        heads = feature(h, 0, 1).vectors
        now = time_ns("2026-02-01T00:00:00Z")
        before = score(data, images, h, now)
        local, batch = {}, []
        self.assertEqual(score(data, images, h, now, local=local, heads=heads), before)
        self.assertEqual(score_batch(data, images, [h], now, local=batch, heads={h: heads}), [before])
        self.assertEqual(batch, [local])
        self.assertEqual(local["other"]["headDistance"], 0.)
        self.assertEqual(local["other"]["distance"], .5)
        self.assertEqual(len(images[h].vectors), 1)

    def test_local_feedback_is_per_person_and_excludes_query_relatives(self):
        data = dataset()
        images = {c*64: feature(c*64, axis) for c, axis in zip("abcdefg", [0,0,0,1,1,1,0])}
        images["q"*64] = feature("q"*64, 1, 0)
        for i, h in enumerate(images):
            data["decisions"].append({
                "target_id": "t", "asset_hash": h, "origin": "manual", "sequence": i,
                "decision": "accepted" if i < 3 else "rejected",
                "created_at": "2026-01-01T00:00:00Z",
            })
        now = time_ns("2026-02-01T00:00:00Z")
        groups = {"g"*64: "q"*64}
        live, batch = {}, []
        original = score(data, images, "q"*64, now, groups=groups, local=live)
        self.assertEqual(score_batch(data, images, ["q"*64], now, groups=groups, local=batch), [original])
        self.assertEqual(batch, [live])
        self.assertEqual(live["t"]["negativeGroups"], 3)
        self.assertEqual(live["t"]["marginCrop"], 1)
        self.assertGreater(live["t"]["margin"], 0)
        data["decisions"][5]["decision"] = "cleared"
        latest = {}
        score(data, images, "q"*64, now, groups=groups, local=latest)
        self.assertIsNone(latest["t"]["margin"])

    def test_personal_and_multi_person_checks_do_not_change_canonical_scores(self):
        data = dataset()
        data["references"] = []
        images = {"q"*64: feature("q"*64, 0, 1)}
        for target, axis in (("t", 0), ("second", 1), ("other", 2)):
            if target != "t":
                data["targets"].append({"id": target, "series_id": "s", "enabled": True})
            for i in range(10):
                h = hashlib.sha256(f"{target}{i}".encode()).hexdigest()
                images[h] = feature(h, axis if i < 5 else 3)
                data["decisions"].append({
                    "sequence": len(data["decisions"])+1, "target_id": target,
                    "asset_hash": h, "origin": "manual",
                    "decision": "accepted" if i < 5 else "rejected",
                    "created_at": "2026-01-01T00:00:00Z",
                })
        now = time_ns("2026-02-01T00:00:00Z")
        baseline = score(data, images, "q"*64, now, groups={})
        live, batch = {}, []
        self.assertEqual(score(data, images, "q"*64, now, groups={}, local=live), baseline)
        self.assertEqual(score_batch(data, images, ["q"*64], now, groups={}, local=batch), [baseline])
        self.assertEqual(batch, [live])
        self.assertEqual(live["t"]["verification"], {
            "personal": True, "multiple": True, "box": [0, 0, 16, 16],
        })
        self.assertEqual(live["second"]["verification"]["box"], [20, 0, 36, 16])
        self.assertNotIn("verification", live["other"])

    def test_matches_calibration_witness_one_vote_per_image_and_knn3(self):
        data = dataset()
        data["decisions"] = [{"sequence": 1, "target_id": "t", "asset_hash": "b"*64,
                              "decision": "accepted", "origin": "manual", "created_at": "2026-01-01T00:00:00Z"}]
        features = {"a"*64: feature("a"*64, 0), "b"*64: feature("b"*64, 1, 0),
                    "c"*64: feature("c"*64, 1, 0)}
        now = time_ns("2026-02-01T00:00:00Z")
        self.assertAlmostEqual(score(data, features, "c"*64, now)["t"], 0)
        replay = Replay(data, features, duplicate_groups({})[0], lag=0, witness="references")
        event = {**data["decisions"][0], "time": time_ns(data["decisions"][0]["created_at"])}
        replay.run([], [event]); replay.release(now)
        self.assertEqual(score(data, features, "c"*64, now)["t"], replay.query("t", "c"*64, now)[0]["knn3"])
        # Automatic acceptances cannot add votes.
        data["decisions"][0]["origin"] = "automatic"
        self.assertEqual(score(data, features, "b"*64, now)["t"], 0)

    def test_same_post_transitive_pdq_groups_excluded_and_empty_abstains(self):
        data = dataset()
        data["images"] = {"a"*64: {"pdq": ["0"*64], "source_urls": []},
                          "b"*64: {"pdq": ["0"*64], "source_urls": ["https://x.com/a/status/123"]},
                          "c"*64: {"pdq": [], "source_urls": ["https://x.com/b/status/123/photo/1"]}}
        features = {"a"*64: feature("a"*64, 0), "c"*64: feature("c"*64, 0)}
        self.assertIsNone(score(data, features, "c"*64, time_ns("2026-02-01T00:00:00Z"))["t"])
        self.assertIsNone(score(dataset(), {}, "c"*64, time_ns("2026-02-01T00:00:00Z"))["t"])

    def test_manual_rejection_clear_and_future_labels_do_not_supply_positive_votes(self):
        for decision in ("rejected", "cleared"):
            data = dataset()
            data["decisions"] = [{"sequence": 1, "target_id": "t", "asset_hash": "a"*64,
                                  "decision": decision, "origin": "manual", "created_at": "2026-01-01T00:00:00Z"}]
            features = {"a"*64: feature("a"*64, 0), "c"*64: feature("c"*64, 0)}
            self.assertIsNone(score(data, features, "c"*64, time_ns("2026-02-01T00:00:00Z"))["t"])
            self.assertEqual(score(data, features, "c"*64, time_ns("2025-01-01T00:00:00Z"))["t"], 0)

    def test_worker_protocol_cache_extraction_reuse_fallback_and_identity(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / "image.png"; path.write_bytes(b"fixture-source")
            h = hashlib.sha256(path.read_bytes()).hexdigest()
            cache = root / ".cache/characters"
            base = feature(h, 0)
            S36FeatureCache(cache, cleanup=False).write(base)
            encoder = Mock(); encoder.extract.return_value = base
            model = SimpleNamespace(cache_root=cache, encoder_for=Mock(return_value=encoder))
            S36FeatureCache(cache, cleanup=False).write(feature("a"*64, 0))
            snapshot = root / "snapshot.json"; snapshot.write_text(json.dumps(dataset()))
            request = {"featureId": feature_id(), "targets": ["t"], "snapshotPath": str(snapshot),
                       "assetId": "asset", "hash": h, "path": str(path), "mediaKind": "image", "scoredAt": "2026-02-01T00:00:00Z"}
            with patch("replay_eval.current_policy", side_effect=AssertionError("packaged runtime has no Rust sources")):
                first = handle(model, request)
            self.assertEqual(first["type"], "s36_shadow_result")
            self.assertEqual(first["scores"], {"t": 0.0})
            self.assertEqual(handle(model, request), first)
            encoder.extract.assert_not_called()
            model.encoder_for.assert_not_called()
            with self.assertRaisesRegex(ValueError, "identity"):
                handle(model, {**request, "featureId": "f"*64})
            with self.assertRaisesRegex(ValueError, "roster"):
                handle(model, {**request, "targets": ["foreign"]})
            self.assertIsNone(handle(model, {**request, "mediaKind": "video"})["scores"]["t"])
            base.fallback, base.boxes = True, []
            S36FeatureCache(cache, cleanup=False).write(base)
            self.assertIsNone(handle(model, request)["scores"]["t"])
            # The complete request never opens any database.
            with patch("sqlite3.connect", side_effect=AssertionError("DB forbidden")):
                handle(model, request)

    def test_scan_worker_dispatch_keeps_native_query_after_shadow_failure(self):
        import scan_worker
        for fail in (False, True):
            cache = Mock(hits=0, misses=0)
            cache.extract.return_value = feature("c"*64, 0)
            inbox = Mock()
            inbox.get.side_effect = [json.dumps({"type": "s36_shadow"}),
                                     json.dumps({"type": "load_query", "assetId": "q", "hash": "c"*64, "path": "/fixture/image"}),
                                     KeyboardInterrupt()]
            response = {"type": "s36_shadow_result", "scores": {"t": 0.1}}
            with patch.object(scan_worker.sys, "argv", ["scan_worker.py", "--models", "/fixture/models", "--cache", "/fixture/cache", "--augmentation-model", "/fixture/s36"]), \
                 patch.object(scan_worker.sys, "stdin", Mock()), \
                 patch.object(scan_worker.threading, "Thread"), \
                 patch.object(scan_worker.queue, "Queue", return_value=inbox), \
                 patch.object(scan_worker, "configured_encoder"), \
                 patch.object(scan_worker, "PrimaryCache", return_value=cache), \
                 patch.object(scan_worker, "emit") as emit, \
                 patch("character_augmentation.augmenter", return_value=(Mock(), None)), \
                 patch("s36_shadow.handle", side_effect=ValueError("fixture failure") if fail else None, return_value=response):
                with self.assertRaises(KeyboardInterrupt):
                    scan_worker.main()
            messages = [call.args[0] for call in emit.call_args_list]
            self.assertEqual(messages[0]["type"], "ready")
            self.assertEqual(messages[1]["type"], "s36_shadow_unavailable" if fail else "s36_shadow_result")
            self.assertEqual(messages[2]["type"], "query_loaded")
            self.assertEqual(messages[2]["contentHash"], "c"*64)

    def test_cancel_control_is_consumed_without_becoming_a_native_request(self):
        import io
        import queue
        import threading
        import scan_worker
        inbox, cancel = queue.Queue(), threading.Event()
        lines = io.StringIO('{"type":"s36_shadow"}\n{"type":"s36_shadow_cancel"}\n')
        with patch.object(scan_worker.sys, "stdin", lines), \
             patch.object(scan_worker.os, "_exit", side_effect=EOFError):
            with self.assertRaises(EOFError):
                scan_worker.read_requests(inbox, cancel)
        self.assertTrue(cancel.is_set())
        self.assertEqual(inbox.qsize(), 1)
        self.assertEqual(json.loads(inbox.get())["type"], "s36_shadow")
        with self.assertRaisesRegex(ValueError, "preempted"):
            handle(Mock(), {}, cancelled=cancel.is_set)

    def test_cached_only_validates_missing_corrupt_fallback_without_inference(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cache = S36FeatureCache(root / "cache", cleanup=False)
            snapshot = root / "snapshot.json"; snapshot.write_text(json.dumps(dataset()))
            model = SimpleNamespace(cache_root=root / "cache", encoder_for=Mock(side_effect=AssertionError("inference forbidden")))
            request = {"cachedOnly": True, "featureId": feature_id(), "targets": ["t"],
                       "snapshotPath": str(snapshot), "assetId": "q", "hash": "c"*64,
                       "mediaKind": "image", "scoredAt": "2026-02-01T00:00:00Z"}
            cache.write(feature("a"*64, 0))
            with patch("s36_shadow.extract_query", side_effect=AssertionError("extraction forbidden")):
                self.assertFalse(handle(model, request)["queryAvailable"])
                cache.path("c"*64).write_bytes(b"corrupt")
                self.assertFalse(handle(model, request)["queryAvailable"])
                fallback = feature("c"*64, 0); fallback.fallback = True; fallback.boxes = []
                cache.write(fallback)
                self.assertFalse(handle(model, request)["queryAvailable"])
                cache.write(feature("c"*64, 0))
                with patch.object(S36FeatureCache, "write", side_effect=AssertionError("cache writes forbidden")):
                    result = handle(model, request)
                self.assertTrue(result["queryAvailable"])
                self.assertEqual(result["scores"], {"t": 0.0})
            model.encoder_for.assert_not_called()

    def test_group_cache_reused_and_invalidated_by_uncached_bridge_metadata(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder); cache = S36FeatureCache(root / "cache", cleanup=False)
            for h in ("a"*64, "c"*64):
                cache.write(feature(h, 0))
            model = SimpleNamespace(cache_root=root / "cache")
            snapshot = root / "snapshot.json"; data = dataset()
            snapshot.write_text(json.dumps(data))
            request = {"cachedOnly": True, "featureId": feature_id(), "targets": ["t"],
                       "snapshotPath": str(snapshot), "assetId": "q", "hash": "c"*64,
                       "mediaKind": "image", "scoredAt": "2026-02-01T00:00:00Z"}
            with patch("replay_eval.duplicate_groups", wraps=duplicate_groups) as groups:
                self.assertEqual(handle(model, request)["scores"]["t"], 0)
                self.assertEqual(handle(model, request)["scores"]["t"], 0)
                self.assertEqual(groups.call_count, 1)
                data["images"] = {"a"*64: {"pdq": [], "source_urls": ["https://x.com/a/status/1"]},
                                  "b"*64: {"pdq": ["0"*64], "source_urls": ["https://x.com/b/status/1/photo/2"]},
                                  "c"*64: {"pdq": ["0"*63+"1"], "source_urls": []}}
                snapshot.write_text(json.dumps(data))
                self.assertIsNone(handle(model, request)["scores"]["t"])
                self.assertEqual(groups.call_count, 2)
                with self.assertRaisesRegex(ValueError, "preempted"):
                    handle(model, request, cancelled=lambda: True)

    def test_batch_exact_equivalence_with_temporal_witnesses_and_duplicate_groups(self):
        from s36_scoring import unit
        from runtime import FINGERPRINT
        data = dataset()
        data["targets"] += [{"id": "u", "series_id": "s", "enabled": True},
                            {"id": "future", "series_id": "s", "enabled": True,
                             "created_at": "2027-01-01T00:00:00Z"}]
        hashes = [hashlib.sha256(str(i).encode()).hexdigest() for i in range(20)]
        rng = np.random.default_rng(13)
        features = {}
        for i, h in enumerate(hashes[:-1]):
            f = feature(h, *range(1 + i % 3))
            # Nontrivial float32 scores, including multi-person references.
            f.vectors = unit(rng.normal(size=f.vectors.shape).astype(np.float32))
            features[h] = f
        features[hashes[18]].fallback = True
        data["references"] = [
            {"target_id": t, "asset_hash": hashes[i], "kind": "anchor"}
            for t in ("t", "u") for i in range(4)]
        data["references"] += [{"target_id": "t", "asset_hash": hashes[4], "kind": "learned",
                                "created_at": "2026-01-04T00:00:00Z"}]
        data["regions"] = [{"target_id": "u", "asset_hash": hashes[1],
                            "baseline_fingerprint": FINGERPRINT, "bounds": list(features[hashes[1]].boxes[1])}]
        data["decisions"] = [
            {"sequence": i + 1, "target_id": "t" if i % 2 else "u", "asset_hash": hashes[h],
             "decision": decision, "origin": "manual", "created_at": f"2026-01-{day:02}T00:00:00Z"}
            for i, (h, decision, day) in enumerate([
                (5, "accepted", 1), (6, "accepted", 1), (7, "rejected", 2),
                (5, "cleared", 3), (0, "rejected", 4), (8, "accepted", 4),
                (9, "accepted", 5), (1, "cleared", 5), (10, "accepted", 10),
                (18, "accepted", 2), (19, "accepted", 2)])]
        data["images"] = {
            hashes[0]: {"pdq": [], "source_urls": ["https://x.com/a/status/123"]},
            hashes[11]: {"pdq": ["0"*64], "source_urls": ["https://x.com/a/status/123/photo/2"]},
            hashes[12]: {"pdq": ["0"*63+"1"], "source_urls": []}}
        for date in ("2026-01-02", "2026-01-05", "2026-02-01"):
            now = time_ns(date + "T00:00:00Z")
            expected = [score(data, features, h, now) for h in hashes]
            with patch.object(Replay, "run", autospec=True, side_effect=Replay.run) as run:
                actual = score_batch(data, features, hashes, now)
                self.assertEqual(run.call_count, 1)
            self.assertEqual(actual, expected)

    def test_batch_reference_exclusion_changes_automatic_person_resolution(self):
        data = dataset()
        data["references"] = [{"target_id": "t", "asset_hash": h*64, "kind": "anchor"}
                              for h in "abc"]
        features = {"a"*64: feature("a"*64, 0), "b"*64: feature("b"*64, 0, 1),
                    "c"*64: feature("c"*64, 0, 2), "d"*64: feature("d"*64, 0)}
        now = time_ns("2026-02-01T00:00:00Z")
        hashes = [h*64 for h in "abcd"]
        self.assertEqual(score_batch(data, features, hashes, now),
                         [score(data, features, h, now) for h in hashes])
        self.assertIsNone(score_batch(data, features, hashes, now)[0]["t"])

    def test_batch_cancellation_between_queries(self):
        import s36_shadow
        data = dataset()
        features = {h*64: feature(h*64, 0) for h in "abc"}
        cancelled = False
        original = s36_shadow.knn
        def first(*args):
            nonlocal cancelled
            value = original(*args)
            cancelled = True
            return value
        with patch("s36_shadow.knn", side_effect=first) as knn_call:
            with self.assertRaisesRegex(ValueError, "preempted"):
                score_batch(data, features, ["b"*64, "c"*64], time_ns("2026-02-01T00:00:00Z"),
                            cancelled=lambda: cancelled)
            self.assertEqual(knn_call.call_count, 1)

    def test_batch_protocol_bounds_equivalence_and_resident_invalidation(self):
        import s36_shadow
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder); cache = S36FeatureCache(root / "cache", cleanup=False)
            data = dataset()
            snapshot = root / "snapshot.json"; snapshot.write_text(json.dumps(data))
            hashes = [hashlib.sha256(str(i).encode()).hexdigest() for i in range(MAX_BATCH_QUERIES)]
            for h in ["a"*64, *hashes[:-2]]:
                cache.write(feature(h, 0))
            fallback = feature(hashes[-2], 0); fallback.fallback = True; fallback.boxes = []
            cache.write(fallback)
            request = {"cachedOnly": True, "featureId": feature_id(), "targets": ["t"],
                       "snapshotPath": str(snapshot), "scoredAt": "2026-02-01T00:00:00Z"}
            queries = [{"assetId": str(i), "hash": h} for i, h in enumerate(hashes)]
            expected = [{k: v for k, v in handle(SimpleNamespace(cache_root=root / "cache"), {**request, **q}).items() if k != "crops"} for q in queries]
            model = SimpleNamespace(cache_root=root / "cache")
            original = s36_shadow.cached_feature
            with patch("s36_shadow.cached_feature", wraps=original) as read:
                self.assertEqual(handle(model, {**request, "queries": queries})["results"], expected)
                self.assertEqual(read.call_count, len(hashes) + 1)
                read.reset_mock()
                self.assertEqual(handle(model, {**request, "queries": queries})["results"], expected)
                read.assert_not_called()
                # Snapshot labels must be replayed even though vectors are resident.
                data["decisions"] = [{"sequence": 1, "target_id": "t", "asset_hash": "a"*64,
                                      "decision": "rejected", "origin": "manual", "created_at": "2026-01-01T00:00:00Z"}]
                snapshot.write_text(json.dumps(data))
                result = handle(model, {**request, "queries": queries})
                self.assertTrue(all(r["scores"]["t"] is None for r in result["results"]))
                read.assert_not_called()
                data["decisions"] = []; snapshot.write_text(json.dumps(data))
                cache.write(feature("a"*64, 1))
                result = handle(model, {**request, "queries": queries})
                self.assertEqual(result["results"][0]["scores"]["t"], 0.5)
                self.assertEqual(read.call_count, 1)
                cache.path("a"*64).unlink()
                self.assertIsNone(handle(model, {**request, "queries": queries})["results"][0]["scores"]["t"])
            for bad in ([], queries + [{"assetId": "extra", "hash": "e"*64}], [queries[0], queries[0]]):
                with self.assertRaisesRegex(ValueError, "batch"):
                    handle(model, {**request, "queries": bad})
            with patch("s36_shadow.MAX_RESIDENT_FEATURES", 2):
                handle(model, {**request, "queries": queries})
                self.assertLessEqual(len(model.shadow_features.entries), 2)
            with patch("s36_shadow.MAX_RESIDENT_BYTES", 1):
                handle(model, {**request, "queries": queries})
                self.assertLessEqual(model.shadow_features.bytes, 1)

    def test_history_batch_extracts_only_missing_s36_queries(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cache = S36FeatureCache(root / "cache", cleanup=False)
            cache.write(feature("a"*64, 0))
            cache.write(feature("c"*64, 0))
            queries = [{"assetId": "cached", "hash": "c"*64}]
            for name in ("missing", "fallback", "no-geometry"):
                path = root / name
                path.write_bytes(name.encode())
                h = hashlib.sha256(name.encode()).hexdigest()
                queries.append({"assetId": name, "hash": h,
                                "path": str(path), "mediaKind": "image"})
                if name == "no-geometry":
                    queries[-1].pop("path")
            def extract(path, h):
                result = feature(h, 0)
                if path.name == "fallback":
                    result.fallback, result.boxes = True, []
                return result
            encoder = Mock()
            encoder.extract.side_effect = extract
            model = SimpleNamespace(cache_root=root / "cache", encoder_for=Mock(return_value=encoder))
            snapshot = root / "snapshot.json"
            snapshot.write_text(json.dumps(dataset()))
            request = {"cachedOnly": False, "queries": queries, "featureId": feature_id(),
                       "targets": ["t"], "snapshotPath": str(snapshot),
                       "scoredAt": "2026-02-01T00:00:00Z"}
            # Cache-only history must still refuse any inference, even with paths.
            result = handle(model, {**request, "cachedOnly": True})["results"]
            self.assertEqual([r["queryAvailable"] for r in result], [True, False, False, False])
            encoder.extract.assert_not_called()
            result = handle(model, request)["results"]
            self.assertEqual([r["queryAvailable"] for r in result], [True, True, False, False])
            self.assertEqual([r["scores"]["t"] for r in result], [0, 0, None, None])
            self.assertEqual(encoder.extract.call_count, 2)
            # A repeat uses the newly written S36 cache, including fallback.
            self.assertEqual(handle(model, request)["results"], result)
            self.assertEqual(encoder.extract.call_count, 2)
            with self.assertRaisesRegex(ValueError, "preempted"):
                handle(model, request, cancelled=lambda: True)

    def test_resident_normalization_is_exact_across_batches_and_rosters(self):
        import s36_shadow
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            cache = S36FeatureCache(root / "cache", cleanup=False)
            rng = np.random.default_rng(41)
            for h, axes in (("a", [0]), ("b", [0, 1]), ("c", [0, 1, 2])):
                f = feature(h*64, *axes)
                f.vectors = (rng.normal(size=f.vectors.shape) * 7).astype(np.float32)
                cache.write(f)
            snapshot = root / "snapshot.json"
            model = SimpleNamespace(cache_root=root / "cache")
            queries = [{"assetId": h, "hash": h*64} for h in "bc"]
            for target in ("t", "t", "u"):
                data = dataset()
                data["targets"][0].update(id=target, series_id=target)
                data["references"][0]["target_id"] = target
                snapshot.write_text(json.dumps(data))
                request = {"cachedOnly": True, "featureId": feature_id(), "targets": [target],
                           "snapshotPath": str(snapshot), "scoredAt": "2026-02-01T00:00:00Z"}
                expected = [{k: v for k, v in handle(SimpleNamespace(cache_root=root / "cache"), {**request, **q}).items() if k != "crops"} for q in queries]
                warm = hasattr(model, "shadow_features")
                with patch("s36_shadow.cached_feature", wraps=s36_shadow.cached_feature) as read:
                    self.assertEqual(handle(model, {**request, "queries": queries})["results"], expected)
                    if warm:
                        read.assert_not_called()

    def test_feature_identity_matches_pinned_policy_only_with_local_receipt(self):
        from character_encoder import effective_feature_id
        policy = json.loads(Path(__file__).with_name("s36_policy.json").read_text())
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(effective_feature_id(folder), feature_id())
            (Path(folder) / "s36-compatibility.json").write_text(
                json.dumps({feature_id(): policy["feature_id"]}))
            self.assertEqual(effective_feature_id(folder), policy["feature_id"])

    def test_multi_person_manual_witness_without_references_abstains(self):
        data = dataset(); data["references"] = []
        data["decisions"] = [{"sequence": 1, "target_id": "t", "asset_hash": "b"*64,
                              "decision": "accepted", "origin": "manual", "created_at": "2026-01-01T00:00:00Z"}]
        features = {"b"*64: feature("b"*64, 0, 1), "c"*64: feature("c"*64, 0)}
        self.assertIsNone(score(data, features, "c"*64, time_ns("2026-02-01T00:00:00Z"))["t"])


if __name__ == "__main__":
    unittest.main()
