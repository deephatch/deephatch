"""Host-side admission lock for cooperating DeepHatch controllers.

Run all controllers for a physical host under the same trusted OS identity
using one operator-provisioned directory on a stable local filesystem. Keep
that directory outside workloads and verify its ACLs during provisioning.
Never replace the directory or lock file while controllers can be active.
Avoid fork-only children while holding the lock because they inherit its file
descriptor. The descriptor is closed on exec.
"""

import os
import platform
import stat
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path

from ci.policy import HOST_FOR_PLATFORM, Host, Platform

if os.name == "posix":
    import fcntl
else:
    fcntl = None


class HostLockError(RuntimeError):
    """Safe admission could not be established."""


class HostBusy(HostLockError):
    """A controller already holds the lock for this physical host."""


_HOST_SYSTEM = {Host.MAC: "Darwin", Host.ACER: "Linux"}


@contextmanager
def acquire_host_lock(
    directory: Path | str,
    target: Platform,
    *,
    verify_no_orphans: Callable[[Host], bool],
) -> Iterator[Host]:
    """Hold the physical-host lock after a fresh, separate orphan check.

    The caller must keep it held through workload teardown and separately
    enforce Advoura admission, watchdog revocation and Windows exclusivity.
    Closing the lock never stops a workload or proves it has stopped.
    """
    host = HOST_FOR_PLATFORM.get(target)
    if fcntl is None or host is None or platform.system() != _HOST_SYSTEM[host]:
        raise HostLockError("Acquire this target's lock on its POSIX physical host")

    uid = os.geteuid()
    path = Path(directory)
    directory_fd = _open_private_directory(path, uid)
    try:
        name = f"deephatch-ci-{host.value}.lock"
        lock_fd = _open_lock_file(directory_fd, name)
        try:
            lock_info = os.fstat(lock_fd)
            _verify_lock_file(lock_info, uid)
            try:
                fcntl.flock(lock_fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError as exc:
                raise HostBusy("DeepHatch already holds this physical host") from exc
            except OSError as exc:
                raise HostLockError("The physical-host lock could not be acquired") from exc

            _verify_lock_entry(directory_fd, name, lock_info, uid)
            try:
                orphan_free = verify_no_orphans(host)
            except Exception as exc:
                raise HostLockError("The separate DeepHatch orphan check failed") from exc
            if orphan_free is not True:
                raise HostLockError("DeepHatch orphan cleanup is not verified")
            _verify_directory_entry(path, directory_fd, uid)
            _verify_lock_entry(directory_fd, name, lock_info, uid)
            yield host
        finally:
            os.close(lock_fd)
    finally:
        os.close(directory_fd)


def _open_private_directory(path: Path, uid: int) -> int:
    if path.anchor != "/" or len(path.parts) == 1 or ".." in path.parts:
        raise HostLockError("Use an absolute physical-host lock directory")

    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW | os.O_CLOEXEC
    directory_fd = os.open("/", flags)
    try:
        for part in path.parts[1:]:
            parent = os.fstat(directory_fd)
            mode = stat.S_IMODE(parent.st_mode)
            if parent.st_uid not in (0, uid) or (mode & 0o022 and not mode & stat.S_ISVTX):
                raise HostLockError("An ancestor of the lock directory is unsafe")
            child_fd = os.open(part, flags, dir_fd=directory_fd)
            os.close(directory_fd)
            directory_fd = child_fd
        info = os.fstat(directory_fd)
        if info.st_uid != uid or stat.S_IMODE(info.st_mode) != 0o700:
            raise HostLockError("The lock directory must be owned by the controller with mode 0700")
    except (OSError, ValueError) as exc:
        os.close(directory_fd)
        raise HostLockError("The lock directory could not be opened without following links") from exc
    except HostLockError:
        os.close(directory_fd)
        raise
    return directory_fd


def _open_lock_file(directory_fd: int, name: str) -> int:
    flags = os.O_RDWR | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC
    try:
        try:
            return os.open(name, flags | os.O_CREAT | os.O_EXCL, 0o600, dir_fd=directory_fd)
        except FileExistsError:
            return os.open(name, flags, dir_fd=directory_fd)
    except OSError as exc:
        raise HostLockError("The physical-host lock file could not be opened") from exc


def _verify_lock_file(info: os.stat_result, uid: int) -> None:
    if (
        not stat.S_ISREG(info.st_mode)
        or info.st_uid != uid
        or stat.S_IMODE(info.st_mode) != 0o600
        or info.st_nlink != 1
    ):
        raise HostLockError("The lock file must be private, regular, and singly linked")


def _verify_lock_entry(directory_fd: int, name: str, opened: os.stat_result, uid: int) -> None:
    try:
        entry = os.stat(name, dir_fd=directory_fd, follow_symlinks=False)
    except OSError as exc:
        raise HostLockError("The physical-host lock entry became unavailable") from exc
    _verify_lock_file(entry, uid)
    if not os.path.samestat(opened, entry):
        raise HostLockError("The physical-host lock entry was replaced")


def _verify_directory_entry(path: Path, directory_fd: int, uid: int) -> None:
    current_fd = _open_private_directory(path, uid)
    try:
        if not os.path.samestat(os.fstat(directory_fd), os.fstat(current_fd)):
            raise HostLockError("The physical-host lock directory was replaced")
    finally:
        os.close(current_fd)
