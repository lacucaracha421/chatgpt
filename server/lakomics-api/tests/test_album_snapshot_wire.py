"""The shipped Album snapshot route and Pydantic model, exercised as production runs it.

`test_album_authority` builds its own minimal dict route so the authority fences can be
tested in isolation. That cannot catch a model-level wire mismatch, which is exactly what
happened once: the Rust publisher sends `snapshotVersion`, while the production model
declared `snapshot_version` under `extra="forbid"`, so the documented field was rejected
as unknown. These tests therefore drive the real `app.AlbumReplicaPublish` model and the
real `PUT /v1/library/album-snapshot` route.
"""
import sqlite3
import sys
import tempfile
import unittest
from contextlib import contextmanager
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from tests.test_capture_api_stub import fake_s3  # noqa: E402

import app as api_app  # noqa: E402
import album_authority  # noqa: E402
from fastapi.testclient import TestClient  # noqa: E402

SNAPSHOT = "/v1/library/album-snapshot"
LIBRARY = "a" * 32
ASSET = "20000000-0000-4000-8000-000000000001"


def body(version=3):
    """A publisher body using the exact wire keys the Rust client sends."""
    document = {
        "published_at": "2026-09-15T00:00:00Z",
        "albums": [{"id": "root", "name": "업로드용", "parent_id": None,
                    "icon_key": "folder", "color_key": "blue"}],
        "media": [],
    }
    if version is not None:
        document["snapshotVersion"] = version
    if version is not None and version >= album_authority.SNAPSHOT_VERSION:
        document["memberships"] = [{"albumId": "root", "assetId": ASSET}]
    return document


class AlbumSnapshotRouteTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.database_path = Path(self.temp.name) / "lakomics.sqlite3"
        self.original_database_path = api_app.DB_PATH
        self.original_api_token = api_app.API_TOKEN
        api_app.DB_PATH = self.database_path
        api_app.API_TOKEN = "album-wire-token"
        api_app.startup()
        api_app.startup_replication()
        api_app.startup_captures()
        api_app.startup_classifications()
        api_app.startup_album_replica()
        api_app.startup_album_authority()
        fake_s3.objects.clear()
        self.client = TestClient(api_app.app)
        # Activation requires canonical membership to reference a committed server
        # Asset, so the fixture commits one through the real `assets` schema.
        with api_app.get_db() as db:
            db.execute(
                "INSERT OR REPLACE INTO assets(id,kind,object_key,committed,created_at,updated_at)"
                " VALUES(?,'image',?,'1','2026-09-15T00:00:00Z','2026-09-15T00:00:00Z')",
                (ASSET, f"images/{ASSET}/original"))
            db.commit()

    def test_renamed_likes_designation_survives_publication_and_activation(self):
        document = body(3)
        document["albums"][0]["name"] = "Renamed likes"
        document["likesAlbumId"] = "root"
        published = self.client.put(SNAPSHOT, headers={"Authorization": "Bearer album-wire-token"}, json=document)
        self.assertEqual(published.status_code, 200, published.text)
        import api_auth
        import authority
        authority.startup(api_app.get_db)
        api_auth.startup(api_app.get_db)
        with api_app.get_db() as db:
            _, token = api_auth.provision_token(db, "publisher", "likes-wire-test")
            db.commit()
        activation = self.client.post("/v1/albums/authority/activate", headers={"Authorization": f"Bearer {token}"}, json={"libraryId": LIBRARY, "expectedSnapshotDigest": published.json()["snapshotDigest"]})
        self.assertEqual(activation.status_code, 200, activation.text)
        with api_app.get_db() as db:
            self.assertEqual(album_authority.likes_album_id(db, LIBRARY), "root")

    def tearDown(self):
        self.client.close()
        fake_s3.objects.clear()
        api_app.DB_PATH = self.original_database_path
        api_app.API_TOKEN = self.original_api_token
        self.temp.cleanup()

    @property
    def auth(self):
        return {"Authorization": "Bearer album-wire-token"}

    def publish(self, document):
        return self.client.put(SNAPSHOT, headers=self.auth, json=document)

    def test_an_omitted_version_publishes_a_legacy_display_snapshot(self):
        response = self.publish(body(None))
        self.assertEqual(response.status_code, 200, response.text)
        self.assertEqual(response.json()["snapshotVersion"], 1)

    def test_the_current_camel_case_version_publishes_and_reports_its_digest(self):
        response = self.publish(body(3))
        self.assertEqual(response.status_code, 200, response.text)
        payload = response.json()
        self.assertEqual(payload["snapshotVersion"], 3)
        self.assertRegex(payload["snapshotDigest"], r"^[0-9a-f]{64}$")
        with api_app.get_db() as db:
            self.assertEqual(payload["snapshotDigest"],
                             album_authority.stored_snapshot_digest(db))

    def test_an_unsupported_version_returns_the_coded_error(self):
        response = self.publish(body(99))
        self.assertEqual(response.status_code, 422, response.text)
        self.assertEqual(response.json()["detail"]["code"], "unsupportedAlbumSnapshotVersion")
        self.assertEqual(response.json()["detail"]["supported"], [1, 2, 3])

    def test_version_3_without_canonical_membership_returns_the_coded_error(self):
        document = body(3)
        del document["memberships"]
        response = self.publish(document)
        self.assertEqual(response.status_code, 422, response.text)
        self.assertEqual(response.json()["detail"]["code"], "missingAlbumMemberships")


if __name__ == "__main__":
    unittest.main()
