"""Synthetic #30 safety decisions. No transport or service configuration."""

from dataclasses import replace
from datetime import timedelta
import unittest

if __package__:
    from . import test_secure_note_roundtrip as model
else:
    import test_secure_note_roundtrip as model


class AtomicFixture:
    """A deterministic interleaving. One entire commit is an indivisible step."""

    def __init__(self):
        self.row = model.Row("a", model.STAMP, model.encode(model.synthetic()))
        self.neighbor = replace(self.row, identifier="neighbor")
        self.calls = 0
        self.accepted = 0

    def snapshot(self, owner):
        return model.Snapshot(owner.permit, (self.row, self.neighbor))

    def commit(self, request):
        self.calls += 1
        if (request.target != self.row.identifier
                or request.last_known_revision != self.row.date):
            return "stale"
        updated = model.revision(self.row.date) + timedelta(microseconds=1)
        self.row = replace(self.row, raw=request.raw, date=updated.isoformat(timespec="microseconds") + "Z")
        self.accepted += 1
        return self.row


class WritePolicyTests(unittest.TestCase):
    def setUp(self):
        self.service = AtomicFixture()

    def prepare(self, owner, create=False, text="Proposed"):
        options = {"title": "Same title"} if create else {"target": "a"}
        owner.prepare(self.service.snapshot(owner), text, **options)
        self.assertEqual(owner.status, "prepared")

    def send(self, owner):
        return owner.dispatch(self.service.snapshot(owner))

    def assert_blocked(self, owner, create=False):
        self.prepare(owner, create)
        self.assertIsNone(self.send(owner))
        self.assertEqual(owner.status, "blocked")
        # A blocked edit must never fall back to creating a copy, or vice versa.
        owner.prepare(self.service.snapshot(owner), "Another", title="Same title")
        owner.prepare(self.service.snapshot(owner), "Another", target="a")
        self.assertIsNone(self.send(owner))
        self.assertEqual(owner.sent, 0)

    def test_default_never_issues_writes(self):
        for create in (False, True):
            self.assert_blocked(model.Owner(object()), create)

    def test_current_unknown_and_untrusted_capabilities_deny_both_operations(self):
        for backend in (model.Backend.VAULTWARDEN_1_37_5, model.Backend.UNKNOWN,
                        None, True, "SYNTHETIC_EXACT_CAS", object()):
            for create in (False, True):
                policy = model.WritePolicy(backend, allow_synthetic_create=True)
                self.assert_blocked(model.Owner(object(), policy), create)
        for malformed in (None, True, {"allow_synthetic_create": True}):
            self.assert_blocked(model.Owner(object(), malformed))

    def test_create_and_exact_atomic_edit_are_independent(self):
        create_only = model.WritePolicy(model.Backend.SYNTHETIC_CREATE_ONLY,
                                        allow_synthetic_create=True)
        self.assert_blocked(model.Owner(object(), create_only))
        creator = model.Owner(object(), create_only)
        self.prepare(creator, create=True)
        request = self.send(creator)
        self.assertIsNone(request.target)
        self.assertIsNone(request.last_known_revision)
        creator.reply(request, None)
        self.assertEqual(creator.status, "manual-review")
        self.assertIsNone(self.send(creator))
        self.assertEqual(creator.sent, 1)
        for enabled in (False, 1, "true", None):
            policy = model.WritePolicy(model.Backend.SYNTHETIC_EXACT_CAS, enabled)
            self.assert_blocked(model.Owner(object(), policy), create=True)

    def test_two_authorized_writers_pass_preflight_only_one_can_commit(self):
        policy = model.WritePolicy(model.Backend.SYNTHETIC_EXACT_CAS)
        first, second = (model.Owner(object(), policy) for _ in range(2))
        neighbor = self.service.neighbor
        self.prepare(first, text="First change")
        self.prepare(second, text="Second change")
        earlier = self.send(first)
        later = self.send(second)
        self.assertEqual(earlier.last_known_revision, model.STAMP)
        self.assertEqual(later.last_known_revision, model.STAMP)

        # The later request reaches the atomic boundary first. Even one
        # microsecond of drift must invalidate the original writer's revision.
        committed = self.service.commit(later)
        self.assertEqual(committed.date, model.NEXT)
        stale = self.service.commit(earlier)
        self.assertEqual(stale, "stale")
        # A response bound to a different request cannot consume this attempt.
        second.reply(earlier, stale)
        self.assertEqual(second.status, "in-flight")
        first.reply(earlier, stale)
        first.reply(earlier, replace(committed, raw=earlier.raw))
        self.assertEqual(first.status, "conflict")
        second.reply(later, committed)
        full = replace(self.service.snapshot(second), attempt=later.attempt)
        detail = replace(full, rows=(committed,), requested_id=committed.identifier)
        second.reconcile(later, full, detail)
        self.assertEqual(second.status, "verified")
        for owner in (first, second):
            owner.prepare(self.service.snapshot(owner), "Retry", target="a")
            self.assertIsNone(self.send(owner))
            self.assertEqual(owner.sent, 1)
        self.assertEqual(self.service.calls, 2)
        self.assertEqual(self.service.accepted, 1)
        self.assertEqual(self.service.neighbor, neighbor)
        self.assertEqual(model.body(self.service.row.raw)["notes"], "Second change")
