"""Offline admission and merge predicates for the DeepHatch local pilot.

The caller supplies observations verified outside the build workload. This
module neither performs cleanup nor authenticates evidence from GitHub.
"""

from collections.abc import Callable, Iterable
from dataclasses import dataclass
from enum import Enum, auto
from re import fullmatch
from threading import Lock
from time import monotonic
from uuid import UUID, uuid4

SIGNAL_MAX_AGE = 6.0
CLEANUP_TIMEOUT = 10.0


class Host(Enum):
    MAC = "mac"
    ACER = "acer"


class Platform(Enum):
    MACOS = "macos-arm64"
    LINUX_ARM64 = "linux-arm64"
    LINUX_X64 = "linux-amd64"
    WINDOWS_X64 = "windows-amd64"


class Suite(Enum):
    VERIFY = "verify"
    DESKTOP = "desktop"


HOST_FOR_PLATFORM = {
    Platform.MACOS: Host.MAC,
    Platform.LINUX_ARM64: Host.MAC,
    Platform.LINUX_X64: Host.ACER,
    Platform.WINDOWS_X64: Host.ACER,
}


@dataclass(frozen=True)
class AdvouraSignal:
    observed_at: float
    queued: int | None
    running: int | None
    complete: bool

    def idle(self, now: float) -> bool:
        return (
            self.complete is True
            and _fresh(self.observed_at, now)
            and type(self.queued) is int
            and self.queued == 0
            and type(self.running) is int
            and self.running == 0
        )


@dataclass(frozen=True)
class HostHealth:
    host: Host
    observed_at: float
    ready: bool
    under_pressure: bool
    # A fresh check for an orphaned workload is required at initial admission.
    deephatch_idle: bool
    windows_exclusive: bool = False

    def safe(self, host: Host, now: float) -> bool:
        return (
            self.host is host
            and self.ready is True
            and self.under_pressure is False
            and _fresh(self.observed_at, now)
        )


def _fresh(observed_at: float, now: float) -> bool:
    return 0 <= now - observed_at < SIGNAL_MAX_AGE


@dataclass(frozen=True)
class Lease:
    id: UUID
    platform: Platform

    @property
    def host(self) -> Host:
        return HOST_FOR_PLATFORM[self.platform]


class LeaseState(Enum):
    ACTIVE = auto()
    REVOKE = auto()
    QUARANTINED = auto()
    STALE = auto()


@dataclass
class _Attempt:
    lease: Lease
    expires_at: float
    revoked_at: float | None = None
    quarantined: bool = False

    def revoke(self, at: float) -> None:
        if self.revoked_at is None:
            self.revoked_at = at

    def state(self, now: float) -> LeaseState:
        if now >= self.expires_at:
            self.revoke(self.expires_at)
        if self.revoked_at is None:
            return LeaseState.ACTIVE
        if now - self.revoked_at >= CLEANUP_TIMEOUT:
            self.quarantined = True
        return LeaseState.QUARANTINED if self.quarantined else LeaseState.REVOKE


class AdmissionPolicy:
    """Serialize in-process leases and reconcile them when polled by a watchdog."""

    def __init__(self, clock: Callable[[], float] = monotonic) -> None:
        self._clock = clock
        self._lock = Lock()
        self._attempts: dict[Host, _Attempt] = {}
        self._advoura: AdvouraSignal | None = None
        self._invalid_signal_at = float("-inf")
        self._health: dict[Host, HostHealth] = {}
        self._invalid_health_at: dict[Host, float] = {}

    def admit(
        self, platform: Platform, advoura: AdvouraSignal | None, health: HostHealth | None
    ) -> Lease | None:
        with self._lock:
            host = HOST_FOR_PLATFORM[platform]
            now = self._clock()
            self._observe(host, advoura, health, now)
            expires_at = self._expiry(platform, now)
            if (
                host in self._attempts
                or expires_at is None
                or health is None
                or health.deephatch_idle is not True
            ):
                return None
            lease = Lease(uuid4(), platform)
            self._attempts[host] = _Attempt(lease, expires_at)
            return lease

    def refresh(
        self, lease: Lease, advoura: AdvouraSignal | None, health: HostHealth | None
    ) -> LeaseState:
        """Recheck immediately before launch and throughout execution."""
        with self._lock:
            now = self._clock()
            attempt = self._find(lease)
            if attempt is None:
                return LeaseState.STALE
            self._observe(lease.host, advoura, health, now)
            return attempt.state(now)

    def state(self, lease: Lease) -> LeaseState:
        """Poll expiry without renewing the lease or performing teardown."""
        with self._lock:
            attempt = self._find(lease)
            return attempt.state(self._clock()) if attempt else LeaseState.STALE

    def finish(
        self,
        lease: Lease,
        advoura: AdvouraSignal | None,
        health: HostHealth | None,
        *,
        passed: bool,
        cleanup_verified: bool,
    ) -> bool:
        """Accept a result only while its lease is current and cleanup is proven."""
        with self._lock:
            now = self._clock()
            attempt = self._find(lease)
            if attempt is None:
                return False
            self._observe(lease.host, advoura, health, now)
            active = attempt.state(now) is LeaseState.ACTIVE
            if cleanup_verified is not True:
                attempt.revoke(now)
                attempt.quarantined = True
                return False
            if not attempt.quarantined:
                del self._attempts[lease.host]
            return active and passed is True

    def confirm_cleanup(self, lease: Lease, *, verified: bool) -> bool:
        """Release a revoked lease after verified cleanup within its deadline."""
        with self._lock:
            attempt = self._find(lease)
            if attempt is None or attempt.state(self._clock()) is not LeaseState.REVOKE:
                return False
            if verified is not True:
                attempt.quarantined = True
                return False
            del self._attempts[lease.host]
            return True

    def _find(self, lease: Lease) -> _Attempt | None:
        attempt = self._attempts.get(lease.host)
        return attempt if attempt and attempt.lease == lease else None

    def _observe(
        self, host: Host, advoura: AdvouraSignal | None, health: HostHealth | None, now: float
    ) -> None:
        if (
            advoura is None
            or not _fresh(advoura.observed_at, now)
            or advoura.observed_at <= self._invalid_signal_at
            or _older_or_conflicting(advoura, self._advoura)
        ):
            self._invalid_signal_at = now
        else:
            self._advoura = advoura
        if (
            health is None
            or health.host is not host
            or not _fresh(health.observed_at, now)
            or health.observed_at <= self._invalid_health_at.get(host, float("-inf"))
            or _older_or_conflicting(health, self._health.get(host))
        ):
            self._invalid_health_at[host] = now
        else:
            self._health[host] = health
        for attempt in self._attempts.values():
            if attempt.state(now) is not LeaseState.ACTIVE:
                continue
            expires_at = self._expiry(attempt.lease.platform, now)
            if expires_at is None:
                attempt.revoke(now)
            else:
                attempt.expires_at = expires_at

    def _expiry(self, platform: Platform, now: float) -> float | None:
        host = HOST_FOR_PLATFORM[platform]
        advoura, health = self._advoura, self._health.get(host)
        if (
            advoura is None
            or advoura.observed_at <= self._invalid_signal_at
            or not advoura.idle(now)
            or health is None
            or health.observed_at <= self._invalid_health_at.get(host, float("-inf"))
            or not health.safe(host, now)
            or (platform is Platform.WINDOWS_X64 and health.windows_exclusive is not True)
        ):
            return None
        return min(advoura.observed_at, health.observed_at) + SIGNAL_MAX_AGE


def _older_or_conflicting(
    sample: AdvouraSignal | HostHealth, previous: AdvouraSignal | HostHealth | None
) -> bool:
    return previous is not None and (
        sample.observed_at < previous.observed_at
        or (sample.observed_at == previous.observed_at and sample != previous)
    )


@dataclass(frozen=True)
class RepositoryState:
    private: bool
    owner_only: bool
    actions_disabled: bool


@dataclass(frozen=True)
class RunEvidence:
    sha: str
    platform: Platform
    suite: Suite
    passed: bool


@dataclass(frozen=True)
class AstraApproval:
    sha: str
    issue_number: int
    independent: bool


def may_merge(
    candidate_sha: str,
    repository: RepositoryState,
    runs: Iterable[RunEvidence],
    approval: AstraApproval | None,
) -> bool:
    """Check the manual gate against current candidate and verified evidence."""
    if (
        fullmatch(r"[0-9a-f]{40}", candidate_sha) is None
        or repository.private is not True
        or repository.owner_only is not True
        or repository.actions_disabled is not True
        or approval is None
        or approval.sha != candidate_sha
        or approval.independent is not True
        or type(approval.issue_number) is not int
        or approval.issue_number < 1
    ):
        return False
    required = {
        (platform, suite)
        for platform in (Platform.MACOS, Platform.LINUX_X64, Platform.WINDOWS_X64)
        for suite in Suite
    }
    seen = set()
    for run in runs:
        key = (run.platform, run.suite)
        if run.sha != candidate_sha or key not in required:
            continue
        if key in seen or run.passed is not True:
            return False
        seen.add(key)
    return seen == required
