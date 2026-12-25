"""Local SQLite acceptance proof for #87. No service code, transport or real records."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
import sqlite3
from tempfile import TemporaryDirectory
from threading import Barrier
import unittest


STAMP = 1_700_000_000_000_000  # Integer microseconds throughout this model.
LIMIT = 253_402_300_799_999_999
FIRST = bytes([0xA1]) * 32
SECOND = bytes([0xB2]) * 32


def commit_note(db, owner, target, expected, clock, payload):
    """One attempt. A refusal returns None, database errors propagate after rollback."""
    if any(type(n) is not int or not 0 < n <= LIMIT for n in (owner, target, expected, clock)):
        return None
    if expected == LIMIT or type(payload) is not bytes or len(payload) != 32:
        return None
    successor = max(clock, expected + 1)
    db.execute("BEGIN IMMEDIATE")
    try:
        changed = db.execute("""
            UPDATE items SET body = ?, revision = ?
            WHERE id = ? AND owner = ? AND organization IS NULL
              AND kind = 2 AND subtype = 0 AND deleted IS NULL
              AND revision = ?
        """, (payload, successor, target, owner, expected))
        if changed.rowcount != 1:
            db.execute("ROLLBACK")
            return None
        # Model a second, owner-visible side effect in the same transaction.
        if db.execute("UPDATE owners SET changes = changes + 1 WHERE id = ?", (owner,)).rowcount != 1:
            raise sqlite3.IntegrityError("missing synthetic owner")
        db.execute("COMMIT")
    finally:
        if db.in_transaction:
            db.execute("ROLLBACK")
    return successor


class RevisionProof(unittest.TestCase):
    def connect(self):
        db = sqlite3.connect(self.path, timeout=5, isolation_level=None)
        db.execute("PRAGMA foreign_keys = ON")
        return db

    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "proof.sqlite"
        self.db = self.connect()
        self.addCleanup(self.db.close)
        self.db.executescript("""
            CREATE TABLE owners(id INTEGER PRIMARY KEY, changes INTEGER NOT NULL);
            INSERT INTO owners VALUES (1, 0), (2, 0);
            CREATE TABLE items(
                id INTEGER PRIMARY KEY, owner INTEGER NOT NULL REFERENCES owners,
                organization INTEGER, kind INTEGER NOT NULL, subtype INTEGER NOT NULL,
                deleted INTEGER, revision INTEGER NOT NULL, metadata BLOB NOT NULL, body BLOB NOT NULL
            );
        """)
        # Opaque markers stand in for encrypted metadata and payloads.
        self.db.executemany("INSERT INTO items VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)", [
            (*fields, STAMP, bytes([0xC0 + fields[0]]) * 16, bytes([0xD0 + fields[0]]) * 32)
            for fields in [
                (1, 1, None, 2, 0, None), (2, 1, None, 2, 0, None),
                (3, 2, None, 2, 0, None), (4, 1, 9, 2, 0, None),
                (5, 1, None, 1, 0, None), (6, 1, None, 2, 1, None),
                (7, 1, None, 2, 0, STAMP),
            ]
        ])
        self.before = self.snapshot()

    def snapshot(self):
        with closing(self.connect()) as reader:
            reader.execute("BEGIN")
            items = reader.execute("SELECT * FROM items ORDER BY id").fetchall()
            owners = reader.execute("SELECT * FROM owners ORDER BY id").fetchall()
            return items, owners

    def check_commit(self, revision, payload, changes):
        original, *neighbors = self.before[0]
        expected = (*original[:6], revision, original[7], payload)
        self.assertEqual(self.snapshot(), ([expected, *neighbors], [(1, changes), (2, 0)]))

    def test_two_connections_read_same_revision_only_one_wins(self):
        ready = Barrier(2, timeout=5)

        def writer(payload):
            with closing(self.connect()) as db:
                expected = db.execute("SELECT revision FROM items WHERE id = 1").fetchone()[0]
                ready.wait()  # Both reads finish before either transaction starts.
                return commit_note(db, 1, 1, expected, STAMP, payload)

        with ThreadPoolExecutor(max_workers=2) as pool:
            results = list(pool.map(writer, (FIRST, SECOND)))
        self.assertCountEqual(results, [STAMP + 1, None])
        winner = (FIRST, SECOND)[results.index(STAMP + 1)]
        self.check_commit(STAMP + 1, winner, 1)

    def test_equal_backwards_and_forward_clocks(self):
        expected = STAMP
        for count, (clock, successor) in enumerate([
            (STAMP, STAMP + 1), (STAMP - 1, STAMP + 2), (STAMP + 10, STAMP + 10),
        ], start=1):
            payload = FIRST if count % 2 else SECOND
            self.assertEqual(commit_note(self.db, 1, 1, expected, clock, payload), successor)
            self.assertIsNone(commit_note(self.db, 1, 1, expected, clock, SECOND))
            self.check_commit(successor, payload, count)
            expected = successor

    def test_scope_exact_revision_and_invalid_input_refuse_without_effects(self):
        for target in (3, 4, 5, 6, 7, 99):
            self.assertIsNone(commit_note(self.db, 1, target, STAMP, STAMP, FIRST))
        self.assertIsNone(commit_note(self.db, 2, 1, STAMP, STAMP, FIRST))
        for token in (STAMP - 1, STAMP + 1, None, True, float(STAMP), str(STAMP), -1, LIMIT + 1):
            self.assertIsNone(commit_note(self.db, 1, 1, token, STAMP, FIRST))
        self.assertIsNone(commit_note(self.db, 1, 1, STAMP, STAMP, b""))
        self.assertFalse(self.db.in_transaction)
        self.assertEqual(self.snapshot(), self.before)
        self.db.execute("UPDATE items SET revision = ? WHERE id = 1", (LIMIT,))
        exhausted = self.snapshot()
        self.assertIsNone(commit_note(self.db, 1, 1, LIMIT, LIMIT, FIRST))
        self.assertEqual(self.snapshot(), exhausted)

    def test_error_after_item_update_rolls_back_both_effects(self):
        self.db.executescript("""
            CREATE TRIGGER abort_counter BEFORE UPDATE ON owners BEGIN
                SELECT RAISE(ABORT, 'synthetic failure');
            END;
        """)
        with self.assertRaisesRegex(sqlite3.IntegrityError, "synthetic failure"):
            commit_note(self.db, 1, 1, STAMP, STAMP, FIRST)
        self.assertFalse(self.db.in_transaction)
        self.assertEqual(self.snapshot(), self.before)

    def test_deferred_failure_at_commit_leaves_no_partial_change(self):
        self.db.executescript("""
            CREATE TABLE faults(id INTEGER REFERENCES owners DEFERRABLE INITIALLY DEFERRED);
            CREATE TRIGGER fail_commit AFTER UPDATE ON owners BEGIN
                INSERT INTO faults VALUES (999);
            END;
        """)
        with self.assertRaises(sqlite3.IntegrityError):
            commit_note(self.db, 1, 1, STAMP, STAMP, FIRST)
        self.assertFalse(self.db.in_transaction)
        self.assertEqual(self.snapshot(), self.before)
        self.assertEqual(self.db.execute("SELECT count(*) FROM faults").fetchone(), (0,))


if __name__ == "__main__":
    unittest.main()
