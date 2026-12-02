"""The same cases run through the PC Rust grouped query and this read API."""
import base64
import copy
import hashlib
import json
import sqlite3
import sys
import tempfile
import unittest
from unittest import mock
from contextlib import contextmanager
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from fastapi import FastAPI, HTTPException
from fastapi.testclient import TestClient
import mobile_catalog
import mobile_catalog_replica as replica
from mobile_catalog import register_mobile_catalog
from mobile_catalog_query import parse_query, QueryError, freeze_query, search_groups, count_groups

FIXTURE = json.loads((Path(__file__).resolve().parents[3] / "tests/fixtures/mobile-catalog-v1.json").read_text(encoding="utf-8"))
AUTH = {"Authorization": "Bearer catalog-test"}
GROUP_DDL = """CREATE TABLE online_catalog_group_members(provider TEXT,work_id TEXT,catalog_work_id INTEGER,group_id TEXT,thumbnail_valid INTEGER,completeness INTEGER,lineage_terminal INTEGER,PRIMARY KEY(provider,work_id)); CREATE TABLE online_catalog_group_handles(provider TEXT,anchor_work_id TEXT,group_id TEXT,sequence INTEGER,PRIMARY KEY(provider,anchor_work_id));"""

@contextmanager
def source_fixture():
    db = sqlite3.connect(":memory:")
    db.row_factory = sqlite3.Row
    db.executescript(replica.USER_DDL + GROUP_DDL + FIXTURE["setup"])
    try:
        yield db
    finally:
        db.close()

def fixture_projection():
    with source_fixture() as source:
        records, counts = [], {}
        for kind, (table, columns) in replica.TABLES.items():
            owner = "catalog." if kind in ("work", "tag", "translation") else ""
            rows = [dict(row) for row in source.execute("SELECT " + ",".join(columns) + " FROM " + owner + table + " ORDER BY " + ",".join(columns))]
            records.extend({"kind": kind, "value": row} for row in rows)
            counts[kind] = len(rows)
        users = {
            "bookmarks": [list(r) for r in source.execute("SELECT provider,work_id,created_at FROM online_catalog_bookmarks")],
            "hiddenCategories": [list(r) for r in source.execute("SELECT category,created_at FROM online_catalog_hidden_categories")],
            "blockedTags": [list(r) for r in source.execute("SELECT namespace,value,created_at FROM online_catalog_blocked_tags")],
            "preferences": [list(r) for r in source.execute("SELECT provider,anchor_work_id,selected_work_id,edit_revision FROM online_catalog_group_preferences")],
            "decisions": [], "decisionRevision": replica.digest([]),
        }
        for key in ("bookmarks", "hiddenCategories", "blockedTags", "preferences"):
            users[key].sort(key=replica.encode)
    manifest = {"contractVersion": 1, "schemaVersion": 1, "sourceRevision": "fixture-v1", "groupGeneration": 1, "groupDecisionRevision": users["decisionRevision"], "counts": counts}
    data = b"".join((replica.encode(record) + "\n").encode() for record in [{"kind": "manifest", "value": manifest}, *records])
    return data, hashlib.sha256(data).hexdigest(), users

class MobileCatalogQueryTests(unittest.TestCase):
    def test_shared_pc_fixture_exact_representative_policy_and_count(self):
        with source_fixture() as db:
            for case in FIXTURE["queries"]:
                q = freeze_query(db, {k: v for k, v in case.items() if k != "expected"} | {"sort": "latest"})
                rows = search_groups(db, q)
                actual = [[r["groupId"], int(r["providerWorkId"]), r["versionCount"], r["hasBookmarkedVersion"]] for r in rows]
                self.assertEqual(actual, case["expected"], case)
                self.assertEqual(count_groups(db, q), len(actual))
                for sort in ("latest", "views", "hotDay", "hotWeek", "hotMonth"):
                    scoped = freeze_query(db, {**q, "sort": sort})
                    total = count_groups(db, scoped)
                    pages = [r for page in range(total + 1) for r in search_groups(db, scoped, page, 1)]
                    self.assertEqual(len({r["groupId"] for r in pages}), total)
                    self.assertEqual(len(pages), total)
    def test_invalid_queries_and_bounds(self):
        for query in [*FIXTURE["invalid"], "가" * 1366, "a " * 257]:
            with self.assertRaises(QueryError, msg=query[:30]):
                parse_query(query)
    def test_precedence_literals_and_numeric_limits(self):
        self.assertEqual(parse_query("a OR b AND -c")[0], "or")
        self.assertEqual(parse_query('"100%_"'), ("title", "100%_"))
        self.assertEqual(parse_query("category:만화"), ("category", 2))
        with self.assertRaises(QueryError):
            parse_query("id:9223372036854775808")

class MobileCatalogApiTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        @contextmanager
        def get_db():
            db = sqlite3.connect(self.root / "control.sqlite"); db.row_factory = sqlite3.Row
            try:
                yield db
            finally:
                db.close()
        def auth(value):
            if value != AUTH["Authorization"]:
                raise HTTPException(401)
        self.get_db = get_db
        self.app = FastAPI()
        self.gallery_html = '<html><script>const gallery = {"files":[{"name":"001.webp","image":{"url":"https://a.siam-cdn.net/001.webp?expires=1800000000","width":1200,"height":1800}},{"name":"002.webp","image":{"url":"https://siam-cdn.net/002.webp?expires=1800000100","width":1200,"height":1800}}]};</script></html>'
        def gallery_fetcher(_work_id):
            if isinstance(self.gallery_html, Exception):
                raise self.gallery_html
            return self.gallery_html
        start = register_mobile_catalog(self.app, get_db, auth, lambda: self.root / "artifacts", lambda: "catalog-test", gallery_fetcher)
        start()
        self.client = TestClient(self.app)
        self.data, self.digest, self.users = fixture_projection()
    def tearDown(self):
        self.client.close()
        # PC publications can start an index rebuild even without app lifespan.
        # Let its SQLite writes finish before removing the fixture directory.
        thread = self.app.state.catalog_duplicate_index.thread
        if thread is not None:
            thread.join(timeout=5)
            self.assertFalse(thread.is_alive(), "Catalog title index rebuild did not finish")
        self.temp.cleanup()
    def publish(self, base=None, users=None):
        uploaded = self.client.put("/v1/mobile-catalog/replicas/" + self.digest, headers=AUTH, content=self.data)
        self.assertEqual(uploaded.status_code, 200, uploaded.text)
        return self.client.put("/v1/mobile-catalog/publication", headers=AUTH, json={"version": 1, "baseRevision": base, "contentDigest": self.digest, "userSnapshot": users if users is not None else self.users})
    def search(self, **params):
        return self.client.get("/v1/mobile-catalog/search", headers=AUTH, params={"language": "all", **params})
    def test_visibility_only_sync_preserves_catalog_and_other_user_state(self):
        first = self.publish().json()
        policy = {"hiddenCategories": [], "blockedTags": []}
        response = self.client.put("/v1/mobile-catalog/visibility", headers=AUTH, json=policy)
        self.assertEqual(response.status_code, 200, response.text)
        with self.get_db() as db:
            current = replica.current(db)
            users = json.loads(db.execute("SELECT payload FROM mobile_catalog_users WHERE revision=?", [current["user_revision"]]).fetchone()[0])
        for key in ("bookmarks", "preferences", "decisions", "decisionRevision"):
            self.assertEqual(users[key], self.users[key])
        self.assertEqual(users["blockedTags"], [])
        again = self.client.put("/v1/mobile-catalog/visibility", headers=AUTH, json=policy)
        self.assertEqual(again.json()["publicationRevision"], response.json()["publicationRevision"])
        self.assertEqual(self.client.put("/v1/mobile-catalog/visibility", json=policy).status_code, 401)
        self.assertEqual(self.client.put("/v1/mobile-catalog/visibility", headers=AUTH, json={**policy,"bookmarks":[]}).status_code, 422)

    def test_actual_api_runs_shared_fixture(self):
        self.assertEqual(self.publish().status_code, 200)
        for case in FIXTURE["queries"]:
            params = {k: str(v).lower() if isinstance(v, bool) else v for k, v in case.items() if k != "expected"}
            response = self.search(**params)
            self.assertEqual(response.status_code, 200, response.text)
            page = response.json()
            actual = [[r["groupId"], int(r["providerWorkId"]), r["versionCount"], r["hasBookmarkedVersion"]] for r in page["items"]]
            self.assertEqual(actual, case["expected"], case)
            if page["countStatus"] == "ready":
                self.assertIsNone(page["countToken"])
                self.assertEqual(page["totalCount"], len(actual))
            else:
                count = self.client.get("/v1/mobile-catalog/count", headers=AUTH, params={"token": page["countToken"]})
                self.assertEqual(count.status_code, 200, count.text)
                self.assertEqual(count.json()["totalCount"], len(actual))
    def test_status_poll_answers_304_until_a_publication_changes_it(self):
        before = self.client.get("/v1/mobile-catalog/status", headers=AUTH)
        self.assertEqual(before.status_code, 200)
        self.assertFalse(before.json()["ready"])
        etag = before.headers["ETag"]
        cached = self.client.get("/v1/mobile-catalog/status", headers={**AUTH, "If-None-Match": etag})
        self.assertEqual(cached.status_code, 304)
        self.assertEqual(cached.content, b"")
        self.assertEqual(self.publish().status_code, 200)
        after = self.client.get("/v1/mobile-catalog/status", headers={**AUTH, "If-None-Match": etag})
        self.assertEqual(after.status_code, 200)
        self.assertTrue(after.json()["ready"])
        self.assertNotEqual(after.headers["ETag"], etag)
    def test_auth_unpublished_and_query_rejections(self):
        self.assertEqual(self.client.get("/v1/mobile-catalog/status").status_code, 401)
        self.assertFalse(self.search().json()["ready"])
        self.assertEqual(self.search(provider="heliotrope").status_code, 400)
        self.assertEqual(self.search(text="alpha OR").status_code, 422)
        self.assertEqual(self.search(limit=101).status_code, 400)
    def test_tokens_expire_after_two_hours_before_opening_pruned_artifacts(self):
        self.assertEqual(self.publish().status_code, 200)
        issued = 1_800_000_000
        with mock.patch.object(mobile_catalog.time, "time", return_value=issued), \
                mock.patch.object(replica, "prepared_count", return_value=None), \
                mock.patch.object(replica, "prepared_items", return_value=None):
            page = self.search(limit=1).json()
            editions = self.client.get("/v1/mobile-catalog/groups/kHentai/alias2/editions",
                                       headers=AUTH, params={"context": page["context"]})
            self.assertEqual(editions.status_code, 200, editions.text)
            edition_cursor = editions.json()["nextCursor"]
        for token in (page["nextCursor"], page["countToken"], page["context"], edition_cursor):
            self.assertIsNotNone(token)
            encoded = token.split(".")[0]
            payload = json.loads(base64.urlsafe_b64decode(encoded + "=" * (-len(encoded) % 4)))
            self.assertEqual(payload["expires"], issued + 2 * 3600)
        requests = [
            ("/search", {"cursor": page["nextCursor"]}),
            ("/count", {"token": page["countToken"]}),
            ("/works/kHentai/1", {"context": page["context"]}),
            ("/works/kHentai/1/reader", {"context": page["context"]}),
            ("/groups/kHentai/alias2/editions", {"context": page["context"], "cursor": edition_cursor}),
        ]
        with mock.patch.object(mobile_catalog.time, "time", return_value=issued + mobile_catalog.TTL - 1):
            for path, params in requests:
                with self.subTest(path=path, expired=False):
                    reply = self.client.get("/v1/mobile-catalog" + path, headers=AUTH, params=params)
                    self.assertEqual(reply.status_code, 200, reply.text)
        with mock.patch.object(mobile_catalog.time, "time", return_value=issued + mobile_catalog.TTL + 1):
            # A fresh context also lets us test expiry of the editions cursor itself.
            requests.append(("/groups/kHentai/alias2/editions", {
                "context": self.search(limit=1).json()["context"], "cursor": edition_cursor}))
            with mock.patch.object(replica, "open_publication", side_effect=AssertionError("expired snapshot opened")):
                for path, params in requests:
                    with self.subTest(path=path, expired=True):
                        reply = self.client.get("/v1/mobile-catalog" + path, headers=AUTH, params=params)
                        self.assertEqual(reply.status_code, 409, reply.text)
                        self.assertEqual(reply.json()["detail"], "Catalog snapshot expired; refresh")
            self.assertEqual(self.search().status_code, 200)

    def test_old_cursor_count_and_context_stay_pinned_after_new_user_publication(self):
        old = self.publish().json()["publicationRevision"]
        page = self.search(limit=1).json()
        users = copy.deepcopy(self.users); users["bookmarks"] = []
        newer = self.publish(old, users)
        self.assertEqual(newer.status_code, 200, newer.text)
        next_page = self.client.get("/v1/mobile-catalog/search", headers=AUTH, params={"cursor": page["nextCursor"]}).json()
        self.assertEqual(next_page["publicationRevision"], old)
        detail = self.client.get("/v1/mobile-catalog/works/kHentai/1", headers=AUTH, params={"context": page["context"]}).json()
        self.assertTrue(detail["item"]["bookmarked"])
        self.assertEqual(self.client.get("/v1/mobile-catalog/search", headers=AUTH, params={"cursor": page["nextCursor"], "text": "changed"}).status_code, 400)
        self.assertEqual(self.client.get("/v1/mobile-catalog/search", headers=AUTH, params={"cursor": page["nextCursor"] + "x"}).status_code, 400)
    def test_reader_returns_bounded_safe_page_manifest(self):
        self.publish()
        page = self.search(language="korean").json()
        response = self.client.get("/v1/mobile-catalog/works/kHentai/1/reader", headers=AUTH, params={"context": page["context"]})
        self.assertEqual(response.status_code, 200, response.text)
        body = response.json()
        self.assertEqual(body["publicationRevision"], page["publicationRevision"])
        self.assertEqual([item["index"] for item in body["pages"]], [0, 1])
        self.assertEqual(body["manifestExpiresAt"], 1800000000)
        self.assertTrue(all("siam-cdn.net" in item["url"] for item in body["pages"]))
        self.gallery_html = '<script>const gallery = {"files":[{"image":{"url":"https://evil.example/page.webp"}}]};</script>'
        rejected = self.client.get("/v1/mobile-catalog/works/kHentai/1/reader", headers=AUTH, params={"context": page["context"]})
        self.assertEqual(rejected.status_code, 502)

    def test_reader_preserves_shared_provider_failure(self):
        self.publish()
        page = self.search(language="korean").json()
        self.gallery_html = HTTPException(502, "k-hentai temporarily unavailable (DNS/connect/timeout)")
        response = self.client.get("/v1/mobile-catalog/works/kHentai/1/reader", headers=AUTH, params={"context": page["context"]})
        self.assertEqual(response.status_code, 502)
        self.assertEqual(response.json()["detail"], "k-hentai temporarily unavailable (DNS/connect/timeout)")

    def test_parse_reader_pages_prefix_decodes_early_stream_chunks(self):
        import mobile_catalog as mc

        partial = (
            '<html><script>const gallery = {"files":['
            '{"name":"01.webp","image":{"url":"https://img.siam-cdn.net/1.webp?expires=1800000000","width":1000,"height":1400}},'
            '{"name":"02.webp","image":{"url":"https://img.siam-cdn.net/2.webp?expires=1800000000","width":1000,"height":1400}},'
            '{"name":"03.webp","image":{"url":"https://img.siam-cdn.net/3.we'
        )
        pages, closed = mc.parse_reader_pages_prefix(partial, 2)
        self.assertEqual([p["index"] for p in pages], [0, 1])
        self.assertFalse(closed)

        pages_more, closed_more = mc.parse_reader_pages_prefix(partial, 5)
        self.assertEqual([p["index"] for p in pages_more], [0, 1])
        self.assertFalse(closed_more)

        closed_html = (
            '<script>const gallery = {"files":['
            '{"name":"01.webp","image":{"url":"https://img.siam-cdn.net/1.webp"}}]};</script>'
        )
        pages_full, is_closed = mc.parse_reader_pages_prefix(closed_html, 20)
        self.assertEqual(len(pages_full), 1)
        self.assertTrue(is_closed)

        evil_html = '<script>const gallery = {"files":[{"image":{"url":"https://evil.example/1.webp"}},'
        with self.assertRaises(HTTPException):
            mc.parse_reader_pages_prefix(evil_html, 2)

    def test_detail_editions_hide_excluded_manual_selection_and_keep_alias(self):
        self.publish()
        page = self.search(language="korean").json()
        response = self.client.get("/v1/mobile-catalog/groups/kHentai/alias2/editions", headers=AUTH, params={"context": page["context"]})
        self.assertEqual(response.status_code, 200, response.text)
        self.assertIsNone(response.json()["selectedProviderWorkId"])
        self.assertEqual([x["providerWorkId"] for x in response.json()["items"]], ["1"])
        self.assertEqual(self.client.get("/v1/mobile-catalog/works/kHentai/2", headers=AUTH, params={"context": page["context"]}).status_code, 404)
