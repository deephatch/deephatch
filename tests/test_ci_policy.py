import unittest
from dataclasses import replace

from ci.policy import (
    AdmissionPolicy,
    AdvouraSignal,
    AstraApproval,
    Host,
    HostHealth,
    LeaseState,
    Platform,
    RepositoryState,
    RunEvidence,
    Suite,
    may_merge,
)


class AdmissionPolicyTests(unittest.TestCase):
    def setUp(self):
        self.now = 100.0
        self.policy = AdmissionPolicy(lambda: self.now)

    def advoura(self, **updates):
        return replace(AdvouraSignal(self.now, queued=0, running=0, complete=True), **updates)

    def health(self, host=Host.MAC, **updates):
        return replace(
            HostHealth(host, self.now, ready=True, under_pressure=False, deephatch_idle=True),
            **updates,
        )

    def admit_mac(self):
        lease = self.policy.admit(Platform.MACOS, self.advoura(), self.health())
        self.assertIsNotNone(lease)
        return lease

    def test_native_and_container_share_one_slot_per_physical_host(self):
        self.admit_mac()
        self.assertIsNone(
            self.policy.admit(Platform.LINUX_ARM64, self.advoura(), self.health())
        )
        acer = self.health(Host.ACER, windows_exclusive=True)
        self.assertIsNotNone(self.policy.admit(Platform.LINUX_X64, self.advoura(), acer))
        self.assertIsNone(self.policy.admit(Platform.WINDOWS_X64, self.advoura(), acer))

    def test_windows_requires_a_current_exclusivity_proof(self):
        self.assertIsNone(
            self.policy.admit(Platform.WINDOWS_X64, self.advoura(), self.health(Host.ACER))
        )
        self.now += 1
        lease = self.policy.admit(
            Platform.WINDOWS_X64, self.advoura(), self.health(Host.ACER, windows_exclusive=True)
        )
        self.assertIsNotNone(lease)
        self.now += 1
        self.assertIs(
            self.policy.refresh(lease, self.advoura(), self.health(Host.ACER)),
            LeaseState.REVOKE,
        )

    def test_invalid_advoura_signal_rejects_admission(self):
        for signal in (
            None,
            self.advoura(queued=1),
            self.advoura(running=1),
            self.advoura(queued=None),
            self.advoura(complete=False),
            self.advoura(observed_at=self.now - 6),
            self.advoura(observed_at=self.now + 1),
        ):
            with self.subTest(signal=signal):
                policy = AdmissionPolicy(lambda: self.now)
                self.assertIsNone(policy.admit(Platform.MACOS, signal, self.health()))

    def test_health_must_be_fresh_and_orphan_free(self):
        for health in (
            None,
            self.health(Host.ACER),
            self.health(observed_at=self.now - 6),
            self.health(ready=False),
            self.health(under_pressure=True),
            self.health(deephatch_idle=False),
        ):
            with self.subTest(health=health):
                policy = AdmissionPolicy(lambda: self.now)
                self.assertIsNone(policy.admit(Platform.MACOS, self.advoura(), health))

    def test_busy_observation_revokes_every_host_and_blocks_late_success(self):
        mac = self.admit_mac()
        acer = self.policy.admit(Platform.LINUX_X64, self.advoura(), self.health(Host.ACER))
        self.assertIsNotNone(acer)
        self.now += 1
        self.assertIs(
            self.policy.refresh(mac, self.advoura(queued=1), self.health()), LeaseState.REVOKE
        )
        self.assertIs(self.policy.state(acer), LeaseState.REVOKE)
        self.now += 1
        self.assertFalse(
            self.policy.finish(mac, self.advoura(), self.health(), passed=True, cleanup_verified=True)
        )
        self.assertIs(self.policy.state(mac), LeaseState.STALE)

    def test_stale_and_missing_signals_revoke_active_work(self):
        for updates in (None, {"complete": False}, {"observed_at": self.now - 6}):
            with self.subTest(updates=updates):
                self.policy = AdmissionPolicy(lambda: self.now)
                lease = self.admit_mac()
                self.now += 1
                signal = None if updates is None else self.advoura(**updates)
                self.assertIs(self.policy.refresh(lease, signal, self.health()), LeaseState.REVOKE)

    def test_pressure_revokes_one_host_and_cleanup_releases_its_slot(self):
        mac = self.admit_mac()
        acer = self.policy.admit(Platform.LINUX_X64, self.advoura(), self.health(Host.ACER))
        self.assertIsNotNone(acer)
        self.now += 1
        self.assertIs(
            self.policy.refresh(mac, self.advoura(), self.health(under_pressure=True)),
            LeaseState.REVOKE,
        )
        self.assertIs(self.policy.state(acer), LeaseState.ACTIVE)
        self.assertTrue(self.policy.confirm_cleanup(mac, verified=True))
        self.assertIs(self.policy.state(mac), LeaseState.STALE)
        self.now += 1
        self.assertIsNotNone(
            self.policy.admit(Platform.LINUX_ARM64, self.advoura(), self.health())
        )

    def test_renewal_uses_original_sample_age_and_expiry_cannot_be_reversed(self):
        lease = self.admit_mac()
        advoura = self.advoura()
        self.now += 5
        self.assertIs(self.policy.refresh(lease, advoura, self.health()), LeaseState.ACTIVE)
        self.now += 1
        self.assertIs(
            self.policy.refresh(lease, self.advoura(), self.health()), LeaseState.REVOKE
        )

    def test_out_of_order_idle_does_not_clear_newer_activity(self):
        lease = self.admit_mac()
        prior_idle = self.advoura()
        self.now += 1
        self.policy.refresh(lease, self.advoura(running=1), self.health())
        self.assertTrue(self.policy.confirm_cleanup(lease, verified=True))
        self.now += 1
        for _ in range(2):
            self.assertIsNone(self.policy.admit(Platform.MACOS, prior_idle, self.health()))

    def test_cleanup_deadline_includes_time_since_expiry_without_polls(self):
        lease = self.admit_mac()
        self.now += 16
        self.assertFalse(self.policy.confirm_cleanup(lease, verified=True))
        self.assertIs(self.policy.state(lease), LeaseState.QUARANTINED)
        self.assertIsNone(self.policy.admit(Platform.LINUX_ARM64, self.advoura(), self.health()))

    def test_unverified_cleanup_quarantines_and_prevents_success(self):
        lease = self.admit_mac()
        self.now += 1
        self.assertFalse(
            self.policy.finish(lease, self.advoura(), self.health(), passed=True, cleanup_verified=False)
        )
        self.assertIs(self.policy.state(lease), LeaseState.QUARANTINED)
        self.assertIsNone(self.policy.admit(Platform.LINUX_ARM64, self.advoura(), self.health()))

    def test_completion_is_accepted_only_once_and_does_not_release_a_new_lease(self):
        lease = self.admit_mac()
        self.now += 1
        self.assertTrue(
            self.policy.finish(lease, self.advoura(), self.health(), passed=True, cleanup_verified=True)
        )
        self.now += 1
        other = self.admit_mac()
        self.assertFalse(
            self.policy.finish(lease, self.advoura(), self.health(), passed=True, cleanup_verified=True)
        )
        self.assertIs(self.policy.state(other), LeaseState.ACTIVE)


class MergePolicyTests(unittest.TestCase):
    def setUp(self):
        self.sha = "1" * 40
        self.other_sha = "2" * 40
        self.repository = RepositoryState(private=True, owner_only=True, actions_disabled=True)
        self.approval = AstraApproval(self.sha, issue_number=43, independent=True)
        self.runs = [
            RunEvidence(self.sha, platform, suite, passed=True)
            for platform in (Platform.MACOS, Platform.LINUX_X64, Platform.WINDOWS_X64)
            for suite in Suite
        ]
        self.arm = [
            RunEvidence(self.sha, Platform.LINUX_ARM64, suite, passed=True) for suite in Suite
        ]

    def test_supplemental_arm_is_not_required_and_cannot_substitute(self):
        self.assertTrue(may_merge(self.sha, self.repository, self.runs, self.approval))
        self.assertTrue(may_merge(self.sha, self.repository, self.runs + self.arm, self.approval))
        self.assertFalse(
            may_merge(self.sha, self.repository, self.runs[:-1] + self.arm, self.approval)
        )

    def test_rejects_stale_non_green_or_ambiguous_evidence(self):
        last = self.runs[-1]
        for runs in (
            self.runs[:-1] + [replace(last, sha=self.other_sha)],
            self.runs[:-1] + [replace(last, passed=False)],
            self.runs + [replace(last, passed=False)],
            self.runs + [last],
        ):
            with self.subTest(runs=runs):
                self.assertFalse(may_merge(self.sha, self.repository, runs, self.approval))
        self.assertFalse(may_merge(self.sha[:12], self.repository, self.runs, self.approval))

    def test_requires_current_independent_issue_approval(self):
        for approval in (
            None,
            replace(self.approval, sha=self.other_sha),
            replace(self.approval, independent=False),
            replace(self.approval, issue_number=0),
        ):
            with self.subTest(approval=approval):
                self.assertFalse(may_merge(self.sha, self.repository, self.runs, approval))

    def test_requires_private_owner_only_repository_with_actions_off(self):
        for field in ("private", "owner_only", "actions_disabled"):
            with self.subTest(field=field):
                repository = replace(self.repository, **{field: False})
                self.assertFalse(may_merge(self.sha, repository, self.runs, self.approval))
