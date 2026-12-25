"""Fixture databases are thrown away, so do not wait for the disk on every commit.

Each case builds its own schema. On Windows those waits took two thirds of the run.
Only durability across a power cut changes. Journals, locks and WAL stay as they are.
"""
import sqlite3

_connect = sqlite3.connect


def _connect_without_disk_waits(*args, **kwargs):
    db = _connect(*args, **kwargs)
    try:
        db.execute("PRAGMA synchronous=OFF")
    except sqlite3.Error:
        pass  # Damaged or locked fixtures report their error where the case expects it.
    return db


sqlite3.connect = _connect_without_disk_waits
