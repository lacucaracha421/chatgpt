"""Classification snapshot staging: version 1 legacy and version 2 authority-ready.

These tests pin the server-first half of the Classification rolling upgrade. The
recurring hazards are:

* breaking the deployed publisher by tightening version 1, which this batch must not do;
* letting a version-2 publisher omit `assignments`/`roles`, so activation would later
  read "not stated" as "stated empty" and destroy real user state;
* accepting a structurally impossible hierarchy, then having activation reject or
  silently normalize the same bytes;
* collapsing a multi-assigned Asset instead of reporting the disagreement;
* requiring a staged Asset to exist server-side, which would drop the assignment of a
  locally trashed Asset;
* letting a stale publication overwrite a newer staged snapshot;
* leaking canonical collections or `snapshotVersion` into the legacy readers;
* staging accidentally activating authority or fencing the legacy writer.

The fixture drives the shipped routes through `app.py` (with the canonical R2 stub), so
the version handling and staleness check under test are the real ones.
"""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from fastapi.testclient import TestClient

SERVER_DIR = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER_DIR))

# Importing app.py needs R2 credentials and the shared S3 stub, exactly as the shipped
# capture/catalog tests do.
from tests.test_capture_api_stub import fake_s3  # noqa: E402,F401

import api_auth  # noqa: E402
import authority  # noqa: E402
import app as api_app  # noqa: E402
import classification_authority  # noqa: E402
import classification_snapshot  # noqa: E402

SNAPSHOT = "/v1/classifications"
BASELINE = "/v1/classifications/authority/baseline"

ROOT = "10000000-0000-4000-8000-000000000001"
WORK = "10000000-0000-4000-8000-000000000002"
TAG = "10000000-0000-4000-8000-000000000003"
ORIGINALS = "lakomics-originals"

# A real Asset id that exists in the server projection, and one that deliberately does not.
MATERIALIZED = "20000000-0000-4000-8000-000000000001"
UNMATERIALIZED = "20000000-0000-4000-8000-0000000000ff"


def v2_body(**overrides):
    """A minimal, fully valid authority-ready snapshot."""
    body = {
        "snapshotVersion": 2,
        "published_at": "2026-09-16T00:00:00+00:00",
        "entries": [
            {"id": ORIGINALS, "kind": "root", "name": "오리지널", "parentId": None,
             "iconKey": "sparkles", "colorKey": None},
            {"id": ROOT, "kind": "root", "name": "게임", "parentId": None,
             "iconKey": "folder", "colorKey": "blue"},
            {"id": WORK, "kind": "work", "name": "블루 아카이브", "parentId": ROOT,
             "iconKey": None, "colorKey": None},
            {"id": TAG, "kind": "tag", "name": "아로나", "parentId": WORK,
             "iconKey": None, "colorKey": None},
        ],
        "assignments": [
            {"assetId": MATERIALIZED, "classificationId": TAG},
            {"assetId": UNMATERIALIZED, "classificationId": ROOT},
        ],
        "roles": [{"role": "originals", "classificationId": ORIGINALS}],
    }
    body.update(overrides)
    return body


class StagingFixture(unittest.TestCase):
    def setUp(self) -> None:
        self.temp_dir = tempfile.TemporaryDirectory()
        self.database_path = Path(self.temp_dir.name) / "lakomics.sqlite3"
        self.original_database_path = api_app.DB_PATH
        self.original_api_token = api_app.API_TOKEN
        api_app.DB_PATH = self.database_path
        api_app.API_TOKEN = "test-token"
        api_app.startup()
        api_app.startup_classifications()
        api_app.startup_replication()
        # The authority registry and role credentials, so the "staging is not activation"
        # assertions can query real tables and the authority read routes authenticate.
        authority.startup(api_app.get_db)
        classification_authority.startup(api_app.get_db)
        api_auth.startup(api_app.get_db)
        api_app.startup_classification_authority()
        with api_app.get_db() as db:
            # `startup_replication` adds the `committed` column this fixture needs; the
            # Asset row here is only used to prove a *materialized* Asset differs from an
            # unmaterialized one.
            db.execute("INSERT OR IGNORE INTO assets(id,kind,object_key,created_at,updated_at,"
                       "committed) VALUES(?,?,?,?,?,1)",
                       (MATERIALIZED, "image", "library/%s/original" % MATERIALIZED,
                        "2026-09-16T00:00:00Z", "2026-09-16T00:00:00Z"))
            _, self.client_token = api_auth.provision_token(db, "client", "classifications")
            db.commit()
        self.client = TestClient(api_app.app)

    def tearDown(self) -> None:
        self.client.close()
        api_app.DB_PATH = self.original_database_path
        api_app.API_TOKEN = self.original_api_token
        self.temp_dir.cleanup()

    @property
    def auth(self):
        return {"Authorization": "Bearer test-token"}

    @property
    def client_auth(self):
        """A real `client`-role credential, as the authority read routes require."""
        return {"Authorization": f"Bearer {self.client_token}"}

    def publish(self, body, headers=None):
        return self.client.put(SNAPSHOT, headers=headers or self.auth, json=body)

    def stored(self):
        with api_app.get_db() as db:
            row = db.execute("SELECT payload,published_at,revision"
                             " FROM classification_snapshots WHERE singleton=1").fetchone()
        return None if row is None else (json.loads(row["payload"]), row["published_at"],
                                        row["revision"])

    def stored_payload(self):
        state = self.stored()
        return None if state is None else state[0]

    def assert_coded(self, response, status, code):
        self.assertEqual(response.status_code, status, response.text)
        detail = response.json()["detail"]
        if isinstance(detail, dict):
            self.assertEqual(detail["code"], code, detail)
        else:
            self.fail(f"expected coded detail, got {detail!r}")
        return detail

    def authority_state(self):
        with api_app.get_db() as db:
            domains = [tuple(row) for row in db.execute(
                "SELECT library_id,domain,epoch,change_cursor FROM authority_domains")]
            rows = {}
            for table in ("classification_authority_state",
                          "classification_authority_assignments",
                          "classification_authority_roles",
                          "classification_authority_changes",
                          "classification_authority_receipts"):
                try:
                    rows[table] = db.execute(f"SELECT COUNT(*) FROM {table}").fetchone()[0]
                except Exception:
                    rows[table] = None
        return domains, rows


class Version1CompatibilityTests(StagingFixture):
    """The deployed publisher must keep working byte-for-byte."""

    def legacy_body(self, **overrides):
        body = {
            "entries": [
                {"id": "game", "kind": "root", "name": "게임", "parentId": None,
                 "iconKey": None, "colorKey": None, "assetCount": 3},
                {"id": "rpg", "kind": "tag", "name": "RPG", "parentId": "game",
                 "iconKey": None, "colorKey": None, "assetCount": 1},
            ],
            "published_at": "2026-08-31T00:00:00+00:00",
        }
        body.update(overrides)
        return body

    def test_unversioned_publication_round_trips_as_version_1(self):
        response = self.publish(self.legacy_body())
        self.assertEqual(response.status_code, 200, response.text)
        self.assertTrue(response.json()["ok"])
        self.assertEqual(response.json()["snapshotVersion"], 1)
        stored = self.stored_payload()
        self.assertNotIn("assignments", stored)
        self.assertNotIn("roles", stored)
        response = self.client.get(SNAPSHOT, headers=self.auth)
        self.assertEqual(response.status_code, 200, response.text)
        body = response.json()
        self.assertEqual(body["entries"], self.legacy_body()["entries"])
        self.assertEqual(body["published_at"], "2026-08-31T00:00:00+00:00")
        self.assertIn("revision", body)

    def test_version_1_entries_are_stored_verbatim_and_opaque(self):
        """The legacy store never validated these, and the batch must not start now.

        The shipped publisher always serializes a display-only `assetCount`, and can
        carry an appearance key predating the current UI. Tightening version 1 would
        break a deployed client for state that is not canonical staging input.
        """
        body = self.legacy_body(entries=[
            {"id": "game", "kind": "root", "name": "게임", "parentId": None,
             "iconKey": "gamepad", "colorKey": "blue", "assetCount": 99},
        ])
        self.assertEqual(self.publish(body).status_code, 200)
        self.assertEqual(self.stored_payload()["entries"], body["entries"])

    def test_legacy_revision_semantics_are_preserved(self):
        self.publish(self.legacy_body())
        self.assertEqual(self.stored()[2], 1)
        # An identical re-publication at a newer instant does not bump the display count.
        self.publish(self.legacy_body(published_at="2026-09-01T00:00:00+00:00"))
        self.assertEqual(self.stored()[2], 1)
        # Changing the tree does.
        self.publish(self.legacy_body(entries=[{"id": "movie", "kind": "root",
                                                "name": "영화", "parentId": None}],
                                      published_at="2026-09-02T00:00:00+00:00"))
        self.assertEqual(self.stored()[2], 2)

    def test_rejects_unauthenticated_writes(self):
        response = self.client.put(SNAPSHOT, json=self.legacy_body())
        self.assertEqual(response.status_code, 401, response.text)


class Version2AcceptanceTests(StagingFixture):
    def test_valid_version_2_snapshot_is_accepted_and_stored(self):
        response = self.publish(v2_body())
        self.assertEqual(response.status_code, 200, response.text)
        body = response.json()
        self.assertTrue(body["ok"])
        self.assertEqual(body["snapshotVersion"], 2)
        self.assertEqual(len(body["snapshotDigest"]), 64)
        stored = self.stored_payload()
        self.assertEqual(stored["snapshotVersion"], 2)
        self.assertEqual([entry["id"] for entry in stored["entries"]],
                         sorted([ORIGINALS, ROOT, WORK, TAG]))
        self.assertEqual(stored["roles"],
                         [{"role": "originals", "classificationId": ORIGINALS}])
        # `work` is preserved rather than derived from the parent.
        work = next(entry for entry in stored["entries"] if entry["id"] == WORK)
        self.assertEqual((work["kind"], work["parentId"]), ("work", ROOT))

    def test_v2_preserves_legacy_display_entries_and_revision_semantics(self):
        first = v2_body()
        first["entries"] = [{**entry, "assetCount": index + 10}
                              for index, entry in enumerate(first["entries"])]
        response = self.publish(first)
        self.assertEqual(response.status_code, 200, response.text)
        revision = response.json()["revision"]
        authority_digest = response.json()["snapshotDigest"]
        legacy = self.client.get(SNAPSHOT, headers=self.auth).json()["entries"]
        self.assertEqual([entry["assetCount"] for entry in legacy], [10, 11, 12, 13])

        second = {**first, "published_at": "2026-09-17T00:00:00+00:00"}
        response = self.publish(second)
        self.assertEqual(response.status_code, 200, response.text)
        self.assertEqual(response.json()["revision"], revision)

        changed = {**second, "published_at": "2026-09-18T00:00:00+00:00",
                   "entries": [{**entry} for entry in second["entries"]]}
        changed["entries"][0]["assetCount"] += 1
        response = self.publish(changed)
        self.assertEqual(response.status_code, 200, response.text)
        self.assertEqual(response.json()["revision"], revision + 1)
        # assetCount remains a legacy display field, not Classification authority state.
        self.assertEqual(response.json()["snapshotDigest"], authority_digest)

    def test_version_2_requires_explicit_assignments_and_roles(self):
        """An absent canonical collection is not an empty one."""
        for field, code in (("assignments", "missingClassificationAssignments"),
                            ("roles", "missingClassificationRoles")):
            with self.subTest(field=field):
                body = v2_body()
                del body[field]
                self.assert_coded(self.publish(body), 422, code)

    def test_unsupported_snapshot_version_is_rejected(self):
        for version in (0, 3, 99):
            with self.subTest(version=version):
                detail = self.assert_coded(
                    self.publish(v2_body(snapshotVersion=version)), 422,
                    "unsupportedClassificationSnapshotVersion")
                self.assertEqual(detail["supported"], [1, 2])
        self.assertIsNone(self.stored())



class Version2EntryValidationTests(StagingFixture):
    def test_duplicate_classification_ids_are_rejected(self):
        body = v2_body(entries=[{"id": ROOT, "kind": "root", "name": "게임",
                                 "parentId": None},
                                {"id": ROOT, "kind": "root", "name": "다른 이름",
                                 "parentId": None}])
        self.assert_coded(self.publish(body), 422, "duplicateClassificationId")

    def test_an_invalid_snapshot_is_never_stored(self):
        body = v2_body(entries=[{"id": TAG, "kind": "tag", "name": "아로나",
                                 "parentId": "ghost"}])
        self.assertEqual(self.publish(body).status_code, 422)
        self.assertIsNone(self.stored())


class Version2AssignmentTests(StagingFixture):
    def test_assignment_to_an_unmaterialized_asset_is_accepted(self):
        """The trusted PC snapshot must preserve assignment beyond the Asset projection.

        A locally trashed Asset is legitimately absent from the server `assets` table,
        and its Classification assignment must survive staging — the Album activation
        precedent.
        """
        body = v2_body(assignments=[{"assetId": UNMATERIALIZED,
                                     "classificationId": ROOT}])
        self.assertEqual(self.publish(body).status_code, 200)
        self.assertEqual(self.stored_payload()["assignments"],
                         [{"assetId": UNMATERIALIZED, "classificationId": ROOT}])
        with api_app.get_db() as db:
            exists = db.execute("SELECT 1 FROM assets WHERE id=?",
                                (UNMATERIALIZED,)).fetchone()
        self.assertIsNone(exists, "the fixture must not have materialized this Asset")

    def test_duplicate_asset_assignment_is_rejected(self):
        body = v2_body(assignments=[
            {"assetId": MATERIALIZED, "classificationId": ROOT},
            {"assetId": MATERIALIZED, "classificationId": TAG},
        ])
        detail = self.assert_coded(self.publish(body), 422,
                                   "duplicateClassificationAssignment")
        self.assertEqual(detail["assetId"], MATERIALIZED)
        self.assertIsNone(self.stored())

    def test_assignment_to_a_nonexistent_staged_classification_is_rejected(self):
        body = v2_body(assignments=[{"assetId": MATERIALIZED,
                                     "classificationId": "10000000-0000-4000-8000-0000000000aa"}])
        detail = self.assert_coded(self.publish(body), 422,
                                   "invalidClassificationAssignment")
        self.assertEqual(detail["classificationId"],
                         "10000000-0000-4000-8000-0000000000aa")

    def test_assignments_are_stored_deterministically(self):
        """Sorted by Asset, so the stored bytes and digest do not depend on publisher order."""
        first = v2_body(assignments=[{"assetId": MATERIALIZED, "classificationId": TAG},
                                     {"assetId": UNMATERIALIZED,
                                      "classificationId": ROOT}])
        response = self.publish(first)
        self.assertEqual(response.status_code, 200)
        stored = self.stored_payload()["assignments"]
        self.assertEqual([row["assetId"] for row in stored],
                         sorted([MATERIALIZED, UNMATERIALIZED]))
        # The same logical state published in the other order produces the same digest.
        second = v2_body(assignments=list(reversed(first["assignments"])),
                         published_at="2026-09-17T00:00:00+00:00")
        self.assertEqual(self.publish(second).json()["snapshotDigest"],
                         response.json()["snapshotDigest"])


class Version2RoleTests(StagingFixture):
    def test_the_originals_role_is_required(self):
        self.assert_coded(self.publish(v2_body(roles=[])), 422,
                          "missingClassificationOriginalsRole")



class StalePublicationTests(StagingFixture):
    def test_an_older_publication_cannot_replace_a_newer_snapshot(self):
        self.assertEqual(self.publish(v2_body()).status_code, 200)
        older = v2_body(published_at="2026-09-15T00:00:00+00:00",
                        entries=[{"id": ROOT, "kind": "root", "name": "이전",
                                  "parentId": None}],
                        assignments=[],
                        roles=[{"role": "originals", "classificationId": ROOT}])
        detail = self.assert_coded(self.publish(older), 409, "staleClassificationSnapshot")
        self.assertEqual(detail["publishedAt"], "2026-09-16T00:00:00+00:00")
        # The newer staged state is untouched.
        self.assertEqual(self.stored()[1], "2026-09-16T00:00:00+00:00")

    def test_staleness_compares_instants_not_lexicographic_text(self):
        """Offset normalization decides order, not the text of the timestamp.

        ``2026-08-30T20:00:00-07:00`` sorts *before* ``2026-08-31T00:00:00Z`` as text but
        is the *later* instant (2026-08-31T03:00:00Z), so it must be accepted. Comparing
        the strings would wrongly reject this real publication, and comparing them the
        other way would wrongly accept a genuine replay.
        """
        self.assertEqual(self.publish(v2_body(
            published_at="2026-08-31T00:00:00+00:00")).status_code, 200)
        later_in_another_offset = v2_body(published_at="2026-08-30T20:00:00-07:00",
                                         assignments=[])
        self.assertEqual(self.publish(later_in_another_offset).status_code, 200,
                         "a later instant in another offset must be accepted")
        self.assertEqual(self.stored()[1], "2026-08-30T20:00:00-07:00")
        # The previously-newer instant is now genuinely older and must be refused.
        self.assert_coded(self.publish(v2_body(
            published_at="2026-08-31T00:00:00+00:00", assignments=[])),
            409, "staleClassificationSnapshot")

    def test_a_newer_publication_replaces_the_snapshot(self):
        self.assertEqual(self.publish(v2_body()).status_code, 200)
        newer = v2_body(published_at="2026-09-17T00:00:00+00:00", assignments=[])
        self.assertEqual(self.publish(newer).status_code, 200)
        self.assertEqual(self.stored()[1], "2026-09-17T00:00:00+00:00")
        self.assertEqual(self.stored_payload()["assignments"], [])

    def test_an_identical_retry_at_the_same_instant_is_idempotent(self):
        body = v2_body()
        first = self.publish(body)
        self.assertEqual(first.status_code, 200)
        revision_before = self.stored()[2]
        retry = self.publish(body)
        self.assertEqual(retry.status_code, 200, retry.text)
        self.assertEqual(retry.json()["snapshotDigest"], first.json()["snapshotDigest"])
        self.assertEqual(self.stored()[2], revision_before)
        self.assertEqual(self.stored()[1], body["published_at"])

    def test_an_equal_instant_with_different_state_is_rejected(self):
        """An equal instant carrying other content is a replay, not a retry."""
        self.assertEqual(self.publish(v2_body()).status_code, 200)
        conflicting = v2_body(assignments=[])
        self.assert_coded(self.publish(conflicting), 409, "staleClassificationSnapshot")
        self.assertEqual(self.stored_payload()["assignments"],
                         v2_body()["assignments"])

    def test_a_publication_requires_an_aware_timestamp(self):
        for value in ("no-timestamp", "2026-09-16T00:00:00", ""):
            with self.subTest(value=value):
                self.assert_coded(self.publish(v2_body(published_at=value)), 422,
                                  "invalidClassificationSnapshot")


class DigestTests(StagingFixture):
    def test_the_digest_identifies_the_stored_state_not_the_request(self):
        """It is recomputed from stored bytes, so it provably matches what is held."""
        body = v2_body()
        response = self.publish(body)
        self.assertEqual(response.status_code, 200)
        with api_app.get_db() as db:
            stored_payload = db.execute(
                "SELECT payload FROM classification_snapshots WHERE singleton=1").fetchone()[0]
        self.assertEqual(response.json()["snapshotDigest"],
                         classification_snapshot.stored_digest(stored_payload))

    def test_the_digest_changes_when_canonical_state_changes(self):
        first = self.publish(v2_body())
        second = self.publish(v2_body(published_at="2026-09-19T00:00:00+00:00",
                                      assignments=[]))
        self.assertNotEqual(first.json()["snapshotDigest"],
                            second.json()["snapshotDigest"])

    def test_the_digest_ignores_the_publication_instant(self):
        """Restamping is publication bookkeeping, not staging state."""
        first = self.publish(v2_body(published_at="2026-09-16T00:00:00+00:00"))
        second = self.publish(v2_body(published_at="2026-09-16T12:00:00+00:00"))
        self.assertEqual(first.json()["snapshotDigest"],
                         second.json()["snapshotDigest"])


class LegacyReadCompatibilityTests(StagingFixture):
    """A stored version-2 snapshot must stay readable by unchanged consumers."""

    def test_legacy_get_exposes_entries_without_canonical_collections(self):
        self.publish(v2_body())
        response = self.client.get(SNAPSHOT, headers=self.auth)
        self.assertEqual(response.status_code, 200, response.text)
        body = response.json()
        # Legacy readers retain the publisher's display order; authority staging may
        # sort its canonical copy independently.
        self.assertEqual([entry["id"] for entry in body["entries"]],
                         [entry["id"] for entry in v2_body()["entries"]])
        self.assertNotIn("assignments", body)
        self.assertNotIn("roles", body)
        self.assertNotIn("snapshotVersion", body)
        self.assertEqual(body["published_at"], "2026-09-16T00:00:00+00:00")

    def test_the_extension_bootstrap_reports_entries_only(self):
        api_app.startup_extension_profile()
        self.publish(v2_body())
        bootstrap = self.client.get("/v1/extension/bootstrap", headers=self.auth)
        # The bootstrap requires an extension client; with the shipped shared credential
        # the route rejects, which is unchanged behavior. The helper is asserted directly
        # so the entries-only contract is pinned regardless of the credential.
        self.assertIn(bootstrap.status_code, (200, 401))
        snapshot = api_app._classification_snapshot()
        self.assertEqual({key for key in snapshot}, {"entries", "revision"})


class StagingIsNotActivationTests(StagingFixture):
    """2A.1 stages a source; it must not activate the domain or fence the writer."""

    def test_staging_leaves_authority_inactive_and_canonical_tables_empty(self):
        self.assertEqual(self.publish(v2_body()).status_code, 200)
        domains, rows = self.authority_state()
        self.assertEqual(domains, [])
        for table, count in rows.items():
            self.assertEqual(count, 0, f"{table} must stay empty while inactive")
        response = self.client.get(BASELINE, params={"libraryId": "a" * 32, "epoch": "1"},
                                   headers=self.client_auth)
        self.assertEqual(response.status_code, 409, response.text)
        self.assertEqual(response.json()["detail"]["code"], "authorityInactive")

    def test_legacy_writer_is_not_fenced_after_staging(self):
        """Staging is not the fence: the publisher must keep publishing."""
        self.assertEqual(self.publish(v2_body()).status_code, 200)
        later = v2_body(published_at="2026-09-20T00:00:00+00:00", assignments=[])
        self.assertEqual(self.publish(later).status_code, 200)
        legacy = {"entries": [], "published_at": "2026-09-21T00:00:00+00:00"}
        self.assertEqual(self.publish(legacy).status_code, 200)


class StagingBoundTests(StagingFixture):
    """The bound must admit a supported library and still be a bound.

    Sizes are measured from the real encoded shape rather than estimated by hand.
    """

    def test_an_oversized_payload_is_rejected_by_the_streaming_guard(self):
        """The guard applies while reading, so the body never has to be buffered whole."""
        with mock.patch.object(classification_snapshot, "MAX_STAGING_BYTES", 2048):
            response = self.publish(v2_body(assignments=[
                {"assetId": f"20000000-0000-4000-8000-{n:012d}",
                 "classificationId": ROOT} for n in range(60)]))
        self.assertEqual(response.status_code, 413, response.text)



if __name__ == "__main__":
    unittest.main()
