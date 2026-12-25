"""Process-exit tests for #30. Only fixed markers cross the crash boundary."""

from dataclasses import replace
import multiprocessing
import os
from pathlib import Path
import tempfile
import unittest

if __package__:
    from . import test_secure_note_roundtrip as model
else:
    import test_secure_note_roundtrip as model


BEFORE_ACK = 71
AFTER_ACK = 72
# Test recipes, never serialized notes. Each temporary directory hosts one attempt.
MARKERS = {
    "create": (b"fixture-1:create:b:next", b"accepted-create"),
    "edit": (b"fixture-1:edit:a:next", b"accepted-edit"),
}


def fixture(operation, permit):
    base = model.Row("a", model.STAMP, model.encode(model.synthetic()))
    neighbor = replace(base, identifier="neighbor")
    initial = model.Snapshot(permit, (base, neighbor))
    if operation == "create":
        options = {"title": "Same title"}
        value = dict(model.synthetic(), notes="Changed", secureNote={"type": 0})
        result = model.Row("b", model.NEXT, model.encode(value))
        rows = (neighbor, result, base)
    else:
        options = {"target": "a"}
        value = dict(model.synthetic(), notes="Changed")
        result = model.Row("a", model.NEXT, model.encode(value))
        rows = (neighbor, result)
    return initial, options, result, rows


def record(path, marker):
    # Appending makes a repeated request observable, even if identical.
    with path.open("ab") as stream:
        stream.write(marker)
        stream.flush()
        os.fsync(stream.fileno())


def crash(directory, operation, boundary):
    ack, accepted = MARKERS[operation]
    permit = object()
    initial, options, result, _ = fixture(operation, permit)
    owner = model.Owner(permit, model.SYNTHETIC_WRITES)
    owner.prepare(initial, "Changed", **options)
    record(directory / "journal", b"pending:")
    intent = owner.dispatch(replace(initial))
    model.require(intent is not None and owner.sent == 1 and intent.raw == result.raw)
    model.require(intent.target == options.get("target"))
    model.require(intent.last_known_revision == (model.STAMP if operation == "edit" else None))
    record(directory / "server", accepted)
    if boundary == BEFORE_ACK:
        os._exit(BEFORE_ACK)
    owner.reply(intent, result)
    model.require(owner.status == "awaiting-sync")
    record(directory / "journal", ack)
    os._exit(AFTER_ACK)


def matches(path, marker):
    try:
        with path.open("rb") as stream:
            return stream.read(len(marker) + 1) == marker
    except FileNotFoundError:
        return False


def recover(directory, operation, fault):
    # New process, new authorization and attempt. No writer is handed to recovery.
    ack, accepted = MARKERS[operation]
    permit = object()
    owner = model.Owner(permit)
    initial, options, result, _ = fixture(operation, permit)
    receipt = result if matches(directory / "journal", b"pending:" + ack) else None
    if fault == "no-session":
        owner.interrupt()
    request = owner.resume_review(initial, "Changed", receipt, **options)
    reads = []

    def read(identifier):
        reads.append(identifier)
        valid = matches(directory / "server", accepted)
        _, _, target, rows = fixture(operation, permit)
        if identifier is None:
            if fault == "neighbor":
                rows = (replace(rows[0], date=model.NEXT),) + rows[1:]
            if fault == "conflict":
                rows = (rows[0], replace(target, date=model.STAMP)) + rows[2:]
            if fault == "duplicate":
                rows += (replace(target, identifier="other"),)
            valid &= fault != "missing-full"
        else:
            rows = tuple(row for row in rows if row.identifier == identifier)
            if fault == "detail-drift":
                rows = (replace(target, raw=model.encode(model.synthetic())),)
            valid &= fault != "missing-detail"
        attempt = object() if fault == "stale" else request.attempt
        return model.Snapshot(permit, rows, valid, attempt, identifier)

    if request is not None:
        model.require(type(request) is model.Review)
        owner.reconcile(request, read(None), read(request.requested_id))
        model.require(reads == [None, result.identifier])
    # Even a caller attempting to re-prepare and resend cannot obtain an intent.
    owner.prepare(initial, "Changed", **options)
    model.require(owner.dispatch(initial) is None and owner.sent == 0)
    model.require(owner.status in ("verified", "manual-review", "cancelled"))
    record(directory / "outcome", owner.status.encode("ascii"))


class RestartTests(unittest.TestCase):
    def child(self, target, *args, expected=0):
        process = multiprocessing.get_context("spawn").Process(target=target, args=args)
        process.start()
        try:
            process.join(15)
            self.assertEqual(process.exitcode, expected)
        finally:
            if process.is_alive():
                process.kill()
                process.join()
            process.close()

    def check_restart(self, directory, operation, fault, status):
        outcome = directory / "outcome"
        self.child(recover, directory, operation, fault)
        self.assertEqual(outcome.read_bytes(), status)
        outcome.unlink()
        self.assertTrue(matches(directory / "server", MARKERS[operation][1]))

    def test_exit_after_acceptance_before_reply_stays_unresolved(self):
        for operation in MARKERS:
            with self.subTest(operation=operation), tempfile.TemporaryDirectory() as folder:
                directory = Path(folder)
                self.child(crash, directory, operation, BEFORE_ACK, expected=BEFORE_ACK)
                self.assertTrue(matches(directory / "journal", b"pending:"))
                for _ in range(2):
                    self.check_restart(directory, operation, "clean", b"manual-review")

    def test_acknowledged_restart_needs_current_full_and_detail(self):
        for operation in MARKERS:
            with self.subTest(operation=operation), tempfile.TemporaryDirectory() as folder:
                directory = Path(folder)
                self.child(crash, directory, operation, AFTER_ACK, expected=AFTER_ACK)
                self.check_restart(directory, operation, "clean", b"verified")
                for fault in ("missing-full", "missing-detail", "neighbor", "conflict",
                              "duplicate", "detail-drift", "stale"):
                    with self.subTest(fault=fault):
                        self.check_restart(directory, operation, fault, b"manual-review")
                self.check_restart(directory, operation, "no-session", b"cancelled")

    def test_missing_truncated_stale_or_wrong_receipt_cannot_authorize_replay(self):
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            self.child(crash, directory, "create", AFTER_ACK, expected=AFTER_ACK)
            journal = directory / "journal"
            journal.unlink()
            self.check_restart(directory, "create", "clean", b"manual-review")
            for marker in (b"pending:fixture-1", b"pending:fixture-0:create:b:next",
                           b"pending:" + MARKERS["edit"][0],
                           b"pending:" + MARKERS["create"][0] + b"extra"):
                journal.write_bytes(marker)
                self.check_restart(directory, "create", "clean", b"manual-review")
