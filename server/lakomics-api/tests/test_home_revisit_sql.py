"""Dependency-free tests for the selection SQL embedded in PC and read by the server."""
import sqlite3
import unittest
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SQL = ROOT.joinpath("home_revisit.sql").read_text(encoding="utf-8")


class SharedSelectionSqlTests(unittest.TestCase):
    def test_twenty_item_limit_and_stable_id_ties(self):
        with closing(sqlite3.connect(":memory:")) as db:
            db.execute("CREATE TABLE fixture_assets(id TEXT, collected_at TEXT)")
            db.executemany("INSERT INTO fixture_assets VALUES (?, '2025-10-10T00:00:00Z')",
                           [(f"asset-{index:02}",) for index in reversed(range(25))])
            rows = db.execute("WITH revisit_assets AS (SELECT * FROM fixture_assets)\n" + SQL,
                              {"day": "2026-10-10"}).fetchall()
            self.assertEqual([row[0] for row in rows], [f"asset-{index:02}" for index in range(20)])
