"""Synthetic acceptance cases for docs/encrypted-cache.md.

The model uses opaque booleans for SDK and platform decisions. It exercises
state transitions without vault data, crypto, filesystem or network access.
"""

from dataclasses import dataclass, replace
import unittest


@dataclass(frozen=True)
class Account:
    target: str
    endpoint: str
    subject: str


@dataclass(frozen=True)
class Session:
    account: Account
    enrollment: int
    serial: int


@dataclass(frozen=True)
class SyncPermit:
    session: Session
    previous: int


@dataclass(frozen=True)
class Candidate:
    account: Account
    enrollment: int
    generation: int
    complete: bool = True
    authenticated: bool = True
    supported: bool = True
    meets_policy: bool = True


class CacheRecoveryTests(unittest.TestCase):
    def setUp(self):
        self.account = Account("vaultwarden", "https://one.invalid/vault", "account-a")
        self.first = Candidate(self.account, 1, 1)
        self.second = Candidate(self.account, 1, 2)
        self.start_session()

    def start_session(self):
        self.cache = CacheRecoveryModel(self.account)
        self.session = self.cache.sign_in(self.account)
        self.store(self.session, self.first)

    def store(self, session, candidate):
        permit = self.cache.begin_sync(session)
        self.assertTrue(self.cache.prepare(permit, candidate))
        self.assertTrue(self.cache.commit(permit, candidate.generation))

    def test_only_an_online_session_for_the_exact_scope_can_read(self):
        for account in (
            replace(self.account, subject="account-b"),
            replace(self.account, endpoint="https://two.invalid/vault"),
            replace(self.account, endpoint="https://one.invalid/other"),
            replace(self.account, target="bitwarden-cloud"),
        ):
            with self.subTest(account=account):
                self.assertIsNone(self.cache.sign_in(account))
        self.assertIsNone(self.cache.sign_in(self.account, online=False))
        self.assertEqual(self.cache.read(self.session), self.first)

    def test_incomplete_or_uncommitted_replacement_preserves_committed_snapshot(self):
        permit = self.cache.begin_sync(self.session)
        self.assertFalse(self.cache.prepare(permit, replace(self.second, complete=False)))
        self.assertFalse(self.cache.commit(permit, 2))
        self.assertTrue(self.cache.prepare(permit, self.second))
        self.cache.restart()
        self.assertIsNone(self.cache.read(self.session))
        self.assertIsNone(self.cache.sign_in(self.account, online=False))
        fresh = self.cache.sign_in(self.account)
        self.assertEqual(self.cache.read(fresh), self.first)
        self.assertNotIn(2, self.cache.files)

    def test_commit_survives_restart_before_obsolete_snapshot_cleanup(self):
        self.store(self.session, self.second)
        self.assertIn(1, self.cache.files)
        self.cache.restart()
        fresh = self.cache.sign_in(self.account)
        self.assertEqual(self.cache.read(fresh), self.second)
        self.assertNotIn(1, self.cache.files)

    def test_bad_replacement_cannot_advance_the_commit(self):
        permit = self.cache.begin_sync(self.session)
        for candidate in (
            replace(self.second, enrollment=2),
            replace(self.second, authenticated=False),
            replace(self.second, supported=False),
            replace(self.second, meets_policy=False),
            self.first,
        ):
            with self.subTest(candidate=candidate):
                self.assertFalse(self.cache.prepare(permit, candidate))
                self.assertFalse(self.cache.commit(permit, candidate.generation))
                self.assertEqual(self.cache.read(self.session), self.first)

    def test_missing_corrupt_or_replayed_commit_requires_fresh_online_sync(self):
        third = replace(self.second, generation=3)
        fourth = replace(self.second, generation=4)
        for current in (
            None,
            replace(self.second, complete=False),
            replace(self.second, authenticated=False),
            replace(self.second, supported=False),
            replace(self.second, meets_policy=False),
            replace(self.second, account=replace(self.account, subject="account-b")),
            replace(self.second, account=replace(self.account, endpoint="https://two.invalid/vault")),
            replace(self.second, account=replace(self.account, endpoint="https://one.invalid/other")),
            replace(self.second, account=replace(self.account, target="bitwarden-cloud")),
            self.first,
        ):
            with self.subTest(current=current):
                self.start_session()
                self.store(self.session, self.second)
                stale = self.cache.begin_sync(self.session)
                self.assertTrue(self.cache.prepare(stale, third))

                self.cache.files[2] = current
                self.assertIn(1, self.cache.files)
                self.assertIsNone(self.cache.read(self.session))
                self.assertIsNone(self.cache.begin_sync(self.session))
                self.assertFalse(self.cache.prepare(stale, fourth))
                self.assertFalse(self.cache.commit(stale, 3))
                self.assertIsNone(self.cache.sign_in(self.account, online=False))

                # Restoring the old bytes cannot make the old generation usable.
                self.cache.files[2] = self.second
                fresh = self.cache.sign_in(self.account)
                self.assertIsNone(self.cache.read(fresh))
                self.assertFalse(self.cache.commit(self.cache.begin_sync(fresh), 3))
                self.store(fresh, fourth)
                self.assertEqual(self.cache.read(fresh), fourth)
                self.assertIsNone(self.cache.read(self.session))

    def test_restart_requires_rebuild_when_commit_is_invalid(self):
        self.cache.files[1] = replace(self.first, authenticated=False)
        self.cache.restart()
        self.cache.files[1] = self.first
        fresh = self.cache.sign_in(self.account)
        self.assertIsNone(self.cache.read(fresh))
        self.store(fresh, self.second)
        self.assertEqual(self.cache.read(fresh), self.second)

    def test_unavailable_commit_authority_never_falls_back_to_local_files(self):
        permit = self.cache.begin_sync(self.session)
        self.assertTrue(self.cache.prepare(permit, self.second))
        self.cache.authority_available = False
        self.assertFalse(self.cache.commit(permit, 2))
        self.assertIsNone(self.cache.read(self.session))
        self.assertIsNone(self.cache.sign_in(self.account))

    def test_late_session_and_superseded_sync_cannot_commit(self):
        permit = self.cache.begin_sync(self.session)
        self.assertTrue(self.cache.prepare(permit, self.second))
        another_sync = self.cache.begin_sync(self.session)
        self.assertFalse(self.cache.commit(another_sync, 2))
        third = replace(self.second, generation=3)
        self.store(self.session, third)
        self.assertFalse(self.cache.commit(permit, 2))

        fourth = replace(third, generation=4)
        permit = self.cache.begin_sync(self.session)
        self.assertTrue(self.cache.prepare(permit, fourth))
        self.cache.lock()
        fresh = self.cache.sign_in(self.account)
        self.assertFalse(self.cache.commit(permit, 4))
        self.assertIsNone(self.cache.read(self.session))
        self.assertEqual(self.cache.read(fresh), third)

    def test_durable_logout_denies_leftover_files_and_prior_enrollment(self):
        permit = self.cache.begin_sync(self.session)
        self.assertTrue(self.cache.prepare(permit, self.second))
        self.assertTrue(self.cache.logout())
        self.assertIn(1, self.cache.files)
        self.assertFalse(self.cache.commit(permit, 2))
        self.cache.restart()
        self.assertIsNone(self.cache.sign_in(self.account))
        self.assertIsNone(self.cache.read(self.session))

        self.cache.enroll(self.account)
        fresh = self.cache.sign_in(self.account)
        self.assertIsNone(self.cache.read(fresh))
        self.assertFalse(self.cache.prepare(self.cache.begin_sync(fresh), self.second))

    def test_unavailable_logout_authority_leaves_process_locked_until_retry(self):
        self.cache.authority_available = False
        self.assertFalse(self.cache.logout())
        self.cache.authority_available = True
        self.assertIsNone(self.cache.read(self.session))
        self.assertIsNone(self.cache.sign_in(self.account))
        self.assertTrue(self.cache.logout())
        self.cache.restart()
        self.assertIsNone(self.cache.sign_in(self.account))


class CacheRecoveryModel:
    def __init__(self, account):
        self.account = account
        self.enrollment = 1
        self.serial = 0
        self.active = True
        self.authority_available = True
        self.logout_pending = False
        self.session = None
        self.committed = 0
        self.recovery_required = False
        self.files = {}
        self.prepared_by = {}

    def sign_in(self, account, *, online=True):
        if not online or not self._usable() or account != self.account:
            return None
        self.serial += 1
        self.session = Session(account, self.enrollment, self.serial)
        return self.session

    def begin_sync(self, session):
        if self._authorized(session):
            return SyncPermit(session, self.committed)
        return None

    def prepare(self, permit, candidate):
        if not self._can_commit(permit):
            return False
        generation = candidate.generation
        if generation <= self.committed or generation in self.files:
            return False
        if not self._valid(candidate, generation):
            return False
        self.files[generation] = candidate
        self.prepared_by[generation] = permit
        return True

    def commit(self, permit, generation):
        if not self._can_commit(permit) or generation <= self.committed:
            return False
        if self.prepared_by.get(generation) is not permit:
            return False
        if not self._valid(self.files.get(generation), generation):
            return False
        self.committed = generation
        self.recovery_required = False
        del self.prepared_by[generation]
        return True

    def read(self, session):
        if self._authorized(session):
            return self._read_committed()
        return None

    def _read_committed(self):
        if not self.committed or self.recovery_required:
            return None
        candidate = self.files.get(self.committed)
        if self._valid(candidate, self.committed):
            return candidate
        self.lock()
        self.recovery_required = True
        return None

    def lock(self):
        self.session = None
        self.prepared_by.clear()

    def logout(self):
        self.lock()
        self.logout_pending = True
        if not self.authority_available:
            return False
        self.active = False
        self.committed = 0
        self.recovery_required = False
        self.logout_pending = False
        return True

    def restart(self):
        self.lock()
        self.logout_pending = False
        if self.authority_available:
            self.files = {
                number: candidate for number, candidate in self.files.items()
                if number == self.committed and self.active
            }
            self._read_committed()

    def enroll(self, account):
        assert self.authority_available and not self.active and account == self.account
        self.enrollment += 1
        self.active = True

    def _usable(self):
        return self.active and self.authority_available and not self.logout_pending

    def _authorized(self, session):
        return self._usable() and session is not None and session == self.session

    def _can_commit(self, permit):
        return (
            permit is not None
            and self._authorized(permit.session)
            and permit.previous == self.committed
        )

    def _valid(self, candidate, generation):
        return (
            candidate is not None
            and candidate.account == self.account
            and candidate.enrollment == self.enrollment
            and candidate.generation == generation
            and candidate.complete
            and candidate.authenticated
            and candidate.supported
            and candidate.meets_policy
        )
