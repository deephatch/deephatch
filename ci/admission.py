"""Compose the local pilot policy and physical-host lock without launching jobs."""

import os
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path
from threading import Lock
from time import monotonic

from ci.host_lock import HostLockError, _open_private_directory, _verify_lock_file, acquire_host_lock
from ci.policy import AdmissionPolicy, AdvouraSignal, Host, HostHealth, Lease, LeaseState, Platform

Signals = tuple[AdvouraSignal | None, HostHealth | None]
ReadSignals = Callable[[Platform], Signals]


class AdmissionDenied(HostLockError):
    """A trusted launcher cannot proceed or accept this result."""


class Attempt:
    """A conditional lease inside the host lock, with a result gated on exit."""

    def __init__(
        self, policy: AdmissionPolicy, lease: Lease, read_signals: ReadSignals, locked_at: float
    ) -> None:
        self._policy = policy
        self._lease = lease
        self._read_signals = read_signals
        self._locked_at = locked_at
        self._result_lock = Lock()
        self._result: bool | None = None
        self._accepted = False
        self._closed = False

    @property
    def lease(self) -> Lease:
        return self._lease

    @property
    def accepted(self) -> bool:
        """Whether a passing result survived all checks, including teardown."""
        return self._accepted

    def recheck(self) -> None:
        """Call before launch and while work is active."""
        self._require_open()
        state = self._policy.refresh(self.lease, *self._signals())
        if state is not LeaseState.ACTIVE:
            raise AdmissionDenied("The DeepHatch lease was revoked")

    def record_result(self, *, passed: bool) -> None:
        self.recheck()
        with self._result_lock:
            self._require_open()
            if self._result is not None:
                self._result = False
                raise AdmissionDenied("An attempt can record only one result")
            self._result = passed is True

    def _close(self) -> bool:
        with self._result_lock:
            self._closed = True
            return self._result is True

    def _require_open(self) -> None:
        if self._closed:
            raise AdmissionDenied("The admission context has closed")

    def _signals(self) -> Signals:
        return _read_current_signals(self._read_signals, self.lease.platform, self._locked_at)


@contextmanager
def admitted_attempt(
    directory: Path | str,
    target: Platform,
    *,
    verify_no_orphans: Callable[[Host], bool],
    read_signals: ReadSignals,
    verify_cleanup: Callable[[Lease], bool],
    clock: Callable[[], float] = monotonic,
) -> Iterator[Attempt]:
    """Hold flock from orphan verification through checked teardown.

    Signal observation times must use the same monotonic clock. The caller
    must enforce rechecks and teardown beyond this context's scope.
    """
    with acquire_host_lock(directory, target, verify_no_orphans=verify_no_orphans) as host:
        locked_at = clock()
        with _journal(directory, host) as (folder_fd, marker):
            _require_recovered(folder_fd, marker)
            policy = AdmissionPolicy(clock)
            lease = policy.admit(target, *_read_current_signals(read_signals, target, locked_at))
            if lease is None:
                raise AdmissionDenied("Current Advoura or host evidence does not permit admission")
            attempt = Attempt(policy, lease, read_signals, locked_at)
            with _record_unverified_work(folder_fd, marker) as marker_fd:
                completed = False
                try:
                    yield attempt
                    completed = True
                finally:
                    passed = attempt._close() and completed
                    cleanup_verified = _verified(verify_cleanup, lease)
                    accepted = policy.finish(
                        lease, *attempt._signals(), passed=passed, cleanup_verified=cleanup_verified
                    )
                    _verify_original_marker(folder_fd, marker, marker_fd)
                    if not cleanup_verified or policy.state(lease) is LeaseState.QUARANTINED:
                        raise AdmissionDenied("Cleanup was not verified within bounds. Host recovery is required")
                    _remove_marker(folder_fd, marker)
                    attempt._accepted = accepted


def recover_host(
    directory: Path | str,
    target: Platform,
    *,
    verify_no_orphans: Callable[[Host], bool],
    verify_cleanup: Callable[[Host], bool],
) -> None:
    """Clear a previous attempt's hold after trusted host-wide verification."""
    with acquire_host_lock(directory, target, verify_no_orphans=verify_no_orphans) as host:
        with _journal(directory, host) as (folder_fd, marker):
            if not _verified(verify_cleanup, host):
                raise AdmissionDenied("Host cleanup is not verified")
            _clear_marker(folder_fd, marker)


def _read_current_signals(read_signals: ReadSignals, target: Platform, locked_at: float) -> Signals:
    try:
        advoura, health = read_signals(target)
        if (
            isinstance(advoura, AdvouraSignal)
            and isinstance(health, HostHealth)
            and advoura.observed_at >= locked_at
            and health.observed_at >= locked_at
        ):
            return advoura, health
    except Exception:
        pass
    return None, None


def _verified(probe: Callable, subject: Host | Lease) -> bool:
    try:
        return probe(subject) is True
    except Exception:
        return False


@contextmanager
def _journal(directory: Path | str, host: Host) -> Iterator[tuple[int, str]]:
    folder_fd = _open_private_directory(Path(directory), os.geteuid())
    try:
        yield folder_fd, f"deephatch-ci-{host.value}.cleanup-required"
    finally:
        os.close(folder_fd)


def _require_recovered(folder_fd: int, marker: str) -> None:
    try:
        os.stat(marker, dir_fd=folder_fd, follow_symlinks=False)
    except FileNotFoundError:
        return
    raise AdmissionDenied("A previous attempt requires verified host recovery")


@contextmanager
def _record_unverified_work(folder_fd: int, marker: str) -> Iterator[int]:
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW | os.O_CLOEXEC
    fd = os.open(marker, flags, 0o600, dir_fd=folder_fd)
    try:
        os.fsync(folder_fd)
        yield fd
    finally:
        os.close(fd)


def _verify_original_marker(folder_fd: int, marker: str, marker_fd: int) -> None:
    try:
        entry = os.stat(marker, dir_fd=folder_fd, follow_symlinks=False)
    except FileNotFoundError as exc:
        with _record_unverified_work(folder_fd, marker):
            pass
        raise AdmissionDenied("The cleanup hold disappeared. Host recovery is required") from exc
    if not os.path.samestat(entry, os.fstat(marker_fd)):
        raise AdmissionDenied("The cleanup hold was replaced. Host recovery is required")
    _verify_lock_file(entry, os.geteuid())


def _clear_marker(folder_fd: int, marker: str) -> None:
    try:
        entry = os.stat(marker, dir_fd=folder_fd, follow_symlinks=False)
    except FileNotFoundError:
        return
    _verify_lock_file(entry, os.geteuid())
    _remove_marker(folder_fd, marker)


def _remove_marker(folder_fd: int, marker: str) -> None:
    os.unlink(marker, dir_fd=folder_fd)
    os.fsync(folder_fd)
