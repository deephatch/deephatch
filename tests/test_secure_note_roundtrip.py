"""Offline #30 acceptance model. All records and revision clocks are synthetic.

No transport, credentials, SDK, persistence or desktop write path. The modeled
owner serializes operations. Every object() token represents a distinct permit.
"""

from dataclasses import dataclass, replace
from datetime import datetime
from enum import Enum, auto
import json
import re
import unittest


MAX_ROWS = 8
MAX_RECORD = 8192
MAX_TITLE = 256
MAX_BODY = 4096


def require(ok):
    if not ok:
        raise ValueError("unsupported synthetic record")


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def encode(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False, allow_nan=False).encode()


def bounded(value, limit):
    require(type(value) is str and 0 < len(value) <= limit and len(value.encode()) <= limit)


def body(raw):
    require(type(raw) is bytes and len(raw) <= MAX_RECORD)
    item = json.loads(raw.decode(), object_pairs_hook=unique)
    require(type(item) is dict and set(item) == {"name", "notes", "type", "secureNote"})
    require(type(item["type"]) is int and item["type"] == 2)
    bounded(item["name"], MAX_TITLE)
    bounded(item["notes"], MAX_BODY)
    note = item["secureNote"]
    require(type(note) is dict and type(note.get("type")) is int and note["type"] == 0)
    # Model a qualified extension container. Require exact JSON value types,
    # preserve opaque members, and decline server-normalized shapes.
    def check(value, depth):
        require(depth <= 6)
        if type(value) is dict:
            require(not {"response", "uris"}.intersection(value))
            for field in value.values():
                check(field, depth + 1)
        elif type(value) is list:
            for field in value:
                check(field, depth + 1)
        else:
            require(type(value) in (str, int, bool, type(None)))

    check(note, 0)
    require(len(encode(item)) <= MAX_RECORD)
    return item


def revision(value):
    require(type(value) is str and re.fullmatch(
        r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{6}Z", value,
    ))
    return datetime.strptime(value, "%Y-%m-%dT%H:%M:%S.%fZ")


@dataclass(frozen=True, repr=False)
class Row:
    identifier: str
    date: str
    raw: bytes
    active_personal_writable: bool = True

    def checked(self):
        require(type(self.identifier) is str and
                re.fullmatch("[a-z0-9-]{1,128}", self.identifier))
        require(self.active_personal_writable is True)
        revision(self.date)
        return replace(self, raw=encode(body(self.raw)))


@dataclass(frozen=True, repr=False)
class Snapshot:
    permit: object
    rows: tuple
    complete_authenticated: bool = True
    attempt: object = None
    requested_id: object = None

    def baseline(self, permit):
        require(self.requested_id is None and self.attempt is None)
        return self.index(permit)

    def index(self, permit):
        require(permit is self.permit and self.complete_authenticated is True)
        require(type(self.rows) is tuple and len(self.rows) <= MAX_ROWS)
        records = {}
        for row in self.rows:
            require(type(row) is Row)
            checked = row.checked()
            require(checked.identifier not in records)
            records[checked.identifier] = checked
        return records


@dataclass(frozen=True, repr=False)
class Intent:
    permit: object
    attempt: object
    target: object
    last_known_revision: object
    raw: bytes


@dataclass(frozen=True, repr=False)
class Review:
    attempt: object
    requested_id: str


class Backend(Enum):
    UNKNOWN = auto()
    VAULTWARDEN_1_37_5 = auto()
    SYNTHETIC_CREATE_ONLY = auto()
    SYNTHETIC_EXACT_CAS = auto()


@dataclass(frozen=True)
class WritePolicy:
    """Trusted offline fixture selection, never a server or renderer claim."""

    backend: Backend = Backend.UNKNOWN
    allow_synthetic_create: bool = False

    def allows(self, intent):
        if intent.target is None:
            return (self.allow_synthetic_create is True
                    and intent.last_known_revision is None
                    and (self.backend is Backend.SYNTHETIC_CREATE_ONLY
                         or self.backend is Backend.SYNTHETIC_EXACT_CAS))
        return (self.backend is Backend.SYNTHETIC_EXACT_CAS
                and intent.last_known_revision is not None)


# The historical round-trip scenarios assume an ideal synthetic service.
SYNTHETIC_WRITES = WritePolicy(Backend.SYNTHETIC_EXACT_CAS, allow_synthetic_create=True)


class Owner:
    """One approved operation. Terminal states never issue another intent."""

    def __init__(self, permit, policy=WritePolicy()):
        require(permit is not None)
        self.permit = permit
        self._policy = policy
        self.status = "idle"
        self._baseline = self._intent = self._ack = None
        self.sent = 0

    def finish(self, status):
        self.status = status
        self._baseline = self._intent = self._ack = None

    def prepare(self, initial, notes, *, target=None, title=None):
        if self.status != "idle":
            return
        try:
            baseline = initial.baseline(self.permit)
            bounded(notes, MAX_BODY)
            if target is None:
                require(len(baseline) < MAX_ROWS)
                bounded(title, MAX_TITLE)
                proposed = {"type": 2, "name": title, "notes": notes, "secureNote": {"type": 0}}
                date = None
            else:
                require(type(target) is str and target in baseline and title is None)
                row = baseline[target]
                proposed = body(row.raw)
                require(notes != proposed["notes"])
                proposed["notes"] = notes
                date = row.date
            raw = encode(proposed)
            body(raw)
        except (ValueError, TypeError, RecursionError):
            self.finish("refused")
            return
        self._baseline = baseline
        self._intent = Intent(self.permit, object(), target, date, raw)
        self.status = "prepared"

    def dispatch(self, fresh):
        if self.status != "prepared":
            return None
        try:
            require(fresh.baseline(self.permit) == self._baseline)
        except (ValueError, TypeError, RecursionError):
            self.finish("conflict")
            return None
        # A fresh read cannot guarantee that the revision stays current
        # between this point and commit. Require an exact, atomic server guard.
        if type(self._policy) is not WritePolicy or not self._policy.allows(self._intent):
            self.finish("blocked")
            return None
        # Mark in-flight before handing the synthetic request to the test.
        self.status = "in-flight"
        self.sent += 1
        return self._intent

    def interrupt(self):
        if self.status in ("idle", "prepared"):
            self.finish("cancelled")
        elif self.status in ("in-flight", "awaiting-sync"):
            self.finish("manual-review")
        self.permit = None

    def reply(self, request, result):
        if self.status != "in-flight":
            return
        if request is not self._intent:
            return
        if result == "stale":
            self.finish("conflict")
            return
        self._accept_ack(request, result)

    def resume_review(self, initial, notes, receipt, *, target=None, title=None):
        """Reconstruct the expected change, returning only a fresh read handle."""
        if self.status != "idle":
            return None
        self.prepare(initial, notes, target=target, title=title)
        if self.status != "prepared":
            self.finish("manual-review")
            return None
        self._accept_ack(self._intent, receipt)
        if self.status != "awaiting-sync":
            return None
        self._intent = Review(object(), self._ack.identifier)
        return self._intent

    def _accept_ack(self, request, result):
        try:
            require(type(result) is Row)
            ack = result.checked()
            require(ack.raw == request.raw)
            if request.target is None:
                require(ack.identifier not in self._baseline)
            else:
                require(ack.identifier == request.target)
                require(revision(ack.date) > revision(request.last_known_revision))
        except (ValueError, TypeError, RecursionError):
            self.finish("manual-review")
            return
        self._ack = ack
        self.status = "awaiting-sync"

    def reconcile(self, request, snapshot, detail):
        if self.status != "awaiting-sync" or request is not self._intent:
            return
        expected = dict(self._baseline)
        expected[self._ack.identifier] = self._ack
        try:
            require(snapshot.attempt is request.attempt and snapshot.requested_id is None)
            require(detail.attempt is request.attempt and detail.requested_id == self._ack.identifier)
            require(snapshot.index(self.permit) == expected)
            require(detail.index(self.permit) == {self._ack.identifier: self._ack})
        except (ValueError, TypeError, RecursionError):
            self.finish("manual-review")
            return
        self.finish("verified")


STAMP = "2026-12-24T12:00:00.000000Z"
NEXT = "2026-12-24T12:00:00.000001Z"


def synthetic():
    return {"name": "Same title", "notes": "Original", "type": 2,
            "secureNote": {"type": 0, "future": {"opaque": ["東京", None, False, 0]}}}


class NoteRoundTripTests(unittest.TestCase):
    def setUp(self):
        self.permit = object()
        self.row = Row("a", STAMP, encode(synthetic()))
        self.start = Snapshot(self.permit, (self.row,))
        self.owner = Owner(self.permit, SYNTHETIC_WRITES)

    def reads(self, request, rows, detail, complete=True):
        return (Snapshot(self.permit, rows, complete, request.attempt),
                Snapshot(self.permit, (detail,), True, request.attempt, detail.identifier))

    def send(self, create=False):
        options = {"title": "Same title"} if create else {"target": "a"}
        self.owner.prepare(self.start, "New 🐣", **options)
        request = self.owner.dispatch(self.start)
        self.assertIsNotNone(request)
        return request, Row("b" if create else "a", NEXT, request.raw)

    def test_create_duplicate_title_then_resync_edit_and_resync(self):
        request, created = self.send(create=True)
        self.assertIsNone(request.last_known_revision)
        self.owner.reply(request, created)
        self.assertEqual(self.owner.status, "awaiting-sync")
        full = Snapshot(self.permit, (created, self.row))
        self.owner.reconcile(request, *self.reads(request, full.rows, created))
        self.assertEqual(self.owner.status, "verified")
        editor = Owner(self.permit, SYNTHETIC_WRITES)
        editor.prepare(full, "Updated", target="b")
        change = editor.dispatch(replace(full, rows=(self.row, created)))
        self.assertEqual(change.last_known_revision, NEXT)
        edited = Row("b", "2026-12-24T12:00:01.000000Z", change.raw)
        editor.reply(change, edited)
        editor.reconcile(change, *self.reads(change, (edited, self.row), edited))
        self.assertEqual(editor.status, "verified")

    def test_edit_preserves_opaque_json_and_detects_type_change_on_readback(self):
        request, edited = self.send()
        expected = synthetic()
        expected["notes"] = "New 🐣"
        self.assertTrue(request.raw == encode(expected))
        self.owner.reply(request, edited)
        expected["secureNote"]["future"]["opaque"][2] = 0
        drift = replace(edited, raw=encode(expected))
        self.owner.reconcile(request, *self.reads(request, (drift,), edited))
        self.assertEqual(self.owner.status, "manual-review")

    def test_unsupported_or_unbounded_edit_never_dispatches(self):
        for raw in (b"{", b"[]", b"x" * (MAX_RECORD + 1), b"\xff",
                    encode(dict(synthetic(), future=True)), encode(dict(synthetic(), type=True)),
                    encode(dict(synthetic(), secureNote={"type": 0, "response": "removed"})),
                    encode(dict(synthetic(), secureNote={"type": False})),
                    encode(dict(synthetic(), secureNote={"type": 0, "opaque": 1.5})),
                    encode(synthetic()).replace(b"{", b'{"type":2,', 1)):
            owner = Owner(self.permit, SYNTHETIC_WRITES)
            snapshot = Snapshot(self.permit, (replace(self.row, raw=raw),))
            owner.prepare(snapshot, "New", target="a")
            self.assertIsNone(owner.dispatch(snapshot))
            self.assertEqual(owner.status, "refused")

    def test_utf8_byte_limits_and_collection_capacity(self):
        for title, notes, expected in (("x" * MAX_TITLE, "é" * 2048, "prepared"),
                                       ("é" * 129, "ok", "refused"),
                                       ("ok", "é" * 2049, "refused"), ("", "ok", "refused")):
            owner = Owner(self.permit, SYNTHETIC_WRITES)
            owner.prepare(self.start, notes, title=title)
            self.assertEqual(owner.status, expected)
        full = Snapshot(self.permit, tuple(replace(self.row, identifier=str(i))
                                          for i in range(MAX_ROWS)))
        self.owner.prepare(full, "New", title="Another")
        self.assertIsNone(self.owner.dispatch(full))

    def test_detail_and_prior_attempt_are_never_full_baselines(self):
        for stale in (replace(self.start, requested_id="a"),
                      replace(self.start, attempt=object()),
                      replace(self.start, requested_id="a", attempt=object())):
            for options in ({"title": "New"}, {"target": "a"}):
                for stage in ("prepare", "dispatch"):
                    with self.subTest(stage=stage, create="title" in options):
                        owner = Owner(self.permit, SYNTHETIC_WRITES)
                        owner.prepare(stale if stage == "prepare" else self.start,
                                      "Changed", **options)
                        self.assertIsNone(owner.dispatch(stale if stage == "dispatch" else self.start))
                        self.assertEqual(owner.sent, 0)
                        self.assertEqual(owner.status, "refused" if stage == "prepare" else "conflict")

    def test_stale_or_untrusted_preflight_is_a_conflict(self):
        for snapshot in (
            Snapshot(object(), (self.row,)), Snapshot(self.permit, (), False),
            Snapshot(self.permit, ()), Snapshot(self.permit, (self.row, self.row)),
            Snapshot(self.permit, (replace(self.row, date=NEXT),)),
            Snapshot(self.permit, (replace(self.row, active_personal_writable=False),)),
            Snapshot(self.permit, (replace(self.row, date="invalid"),)),
            Snapshot(self.permit, (replace(self.row, raw=encode(dict(synthetic(), notes="other"))),)),
        ):
            owner = Owner(self.permit, SYNTHETIC_WRITES)
            owner.prepare(self.start, "New", target="a")
            self.assertIsNone(owner.dispatch(snapshot))
            self.assertEqual(owner.status, "conflict")
            self.assertEqual(owner.sent, 0)

    def test_no_blind_retry_after_unknown_or_conflicting_response(self):
        for create in (True, False):
            for failure in (None, "stale", "timeout", "malformed"):
                self.owner = Owner(self.permit, SYNTHETIC_WRITES)
                request, result = self.send(create)
                self.owner.reply(request, failure)
                self.owner.reply(request, result)
                self.owner.prepare(self.start, "New", title="Another")
                self.assertIsNone(self.owner.dispatch(self.start))
                self.assertEqual(self.owner.sent, 1)
                self.assertEqual(self.owner.status, "conflict" if failure == "stale" else "manual-review")

    def test_lock_or_interruption_blocks_late_traffic(self):
        self.owner.prepare(self.start, "New", target="a")
        self.owner.interrupt()
        self.assertIsNone(self.owner.dispatch(self.start))
        self.assertEqual(self.owner.status, "cancelled")
        for acknowledged in (False, True):
            self.owner = Owner(self.permit, SYNTHETIC_WRITES)
            request, edited = self.send()
            if acknowledged:
                self.owner.reply(request, edited)
            self.owner.interrupt()
            self.owner.reply(request, edited)
            evidence = Snapshot(self.permit, (edited,))
            self.owner.reconcile(request, evidence, evidence)
            self.assertEqual(self.owner.status, "manual-review")
            self.assertIsNone(self.owner.dispatch(self.start))

    def test_response_and_reads_are_bound_to_attempt_and_identity(self):
        request, edited = self.send()
        self.owner.reply(replace(request, attempt=object()), edited)
        self.assertEqual(self.owner.status, "in-flight")
        self.assertIsNone(self.owner.dispatch(self.start))
        self.owner.reply(request, edited)
        evidence = Snapshot(self.permit, (edited,))
        self.owner.reconcile(replace(request), evidence, evidence)
        self.assertEqual(self.owner.status, "awaiting-sync")
        sync, detail = self.reads(request, (edited,), edited)
        self.owner.reconcile(request, sync, replace(detail, permit=object()))
        self.assertEqual(self.owner.status, "manual-review")

    def test_readback_from_other_attempt_or_wrong_requested_id_fails(self):
        for mismatch in ({"attempt": object()}, {"requested_id": "b"}, {"complete_authenticated": False}):
            self.owner = Owner(self.permit, SYNTHETIC_WRITES)
            request, edited = self.send()
            self.owner.reply(request, edited)
            sync, detail = self.reads(request, (edited,), edited)
            self.owner.reconcile(request, sync, replace(detail, **mismatch))
            self.assertEqual(self.owner.status, "manual-review")

    def test_wrong_id_stale_revision_or_lost_extension_is_never_verified(self):
        for override in ({"identifier": "b"}, {"date": STAMP}, {"date": "yesterday"},
                         {"raw": encode(dict(synthetic(), notes="New 🐣", secureNote={"type": 0}))}):
            self.owner = Owner(self.permit, SYNTHETIC_WRITES)
            request, edited = self.send()
            self.owner.reply(request, replace(edited, **override))
            self.assertEqual(self.owner.status, "manual-review")
        self.owner = Owner(self.permit, SYNTHETIC_WRITES)
        request, created = self.send(create=True)
        self.owner.reply(request, replace(created, identifier="a"))
        self.assertEqual(self.owner.status, "manual-review")

    def test_create_readback_rejects_duplicate_missing_and_unrelated_drift(self):
        for error in ("duplicate", "missing", "different", "incomplete"):
            self.owner = Owner(self.permit, SYNTHETIC_WRITES)
            request, created = self.send(create=True)
            self.owner.reply(request, created)
            rows = {
                "duplicate": (self.row, created, replace(created, identifier="c")),
                "missing": (self.row,), "different": (replace(self.row, date=NEXT), created),
                "incomplete": (self.row, created),
            }[error]
            self.owner.reconcile(request, *self.reads(request, rows, created, error != "incomplete"))
            self.assertEqual(self.owner.status, "manual-review")
            self.assertIsNone(self.owner.dispatch(self.start))
