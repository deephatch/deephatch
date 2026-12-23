import os
import platform
import select
import stat
import subprocess
import sys
import tempfile
import unittest
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import Mock, patch

from ci.host_lock import HostBusy, HostLockError, acquire_host_lock
from ci.policy import Host, Platform


HOLD_LOCK = """
import sys
from ci.host_lock import acquire_host_lock
from ci.policy import Platform

with acquire_host_lock(sys.argv[1], Platform(sys.argv[2]), verify_no_orphans=lambda host: True):
    print("held", flush=True)
    sys.stdin.read()
"""

HOSTS = {
    "Darwin": (Host.MAC, Platform.MACOS, Platform.LINUX_ARM64),
    "Linux": (Host.ACER, Platform.LINUX_X64, Platform.WINDOWS_X64),
}


class HostLockPlatformTests(unittest.TestCase):
    def test_windows_target_cannot_acquire_a_lock_from_windows(self):
        with patch("ci.host_lock.platform.system", return_value="Windows"):
            probe = Mock(return_value=True)
            with self.assertRaises(HostLockError):
                with acquire_host_lock("/unused", Platform.WINDOWS_X64, verify_no_orphans=probe):
                    self.fail("A Windows guest must use Acer's physical-host controller")
            probe.assert_not_called()


@unittest.skipUnless(platform.system() in HOSTS, "Mac or Linux POSIX lock required")
class HostLockTests(unittest.TestCase):
    def setUp(self):
        self.host, self.native, self.alternate = HOSTS[platform.system()]
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve(strict=True)
        self.directory = self.root / "locks"
        self.directory.mkdir(mode=0o700)
        self.lock_path = self.directory / f"deephatch-ci-{self.host.value}.lock"

    @contextmanager
    def child_holding_lock(self):
        with subprocess.Popen(
            [sys.executable, "-B", "-c", HOLD_LOCK, str(self.directory), self.native.value],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        ) as child:
            try:
                ready, _, _ = select.select([child.stdout], [], [], 5)
                if not ready or child.stdout.readline().strip() != "held":
                    self.fail("Child did not acquire the physical-host lock")
                yield child
            finally:
                if child.poll() is None:
                    child.kill()
                child.wait(timeout=5)

    def acquire(self, probe=lambda host: True, *, target=None, directory=None):
        return acquire_host_lock(
            self.directory if directory is None else directory,
            self.native if target is None else target,
            verify_no_orphans=probe,
        )

    def test_target_pairs_share_their_host_filename(self):
        for system, (host, primary, secondary) in HOSTS.items():
            with self.subTest(system=system), patch("ci.host_lock.platform.system", return_value=system):
                with self.acquire(target=primary) as acquired:
                    self.assertIs(acquired, host)
                    with self.assertRaises(HostBusy), self.acquire(target=secondary):
                        self.fail("Both targets acquired the same physical host")

    def test_real_process_contention_does_not_run_orphan_check(self):
        probe = Mock(return_value=True)
        with self.child_holding_lock():
            with self.assertRaises(HostBusy), self.acquire(probe, target=self.alternate):
                self.fail("Another process holds this host")
        probe.assert_not_called()

    def test_controller_crash_keeps_path_and_requires_proof_before_reuse(self):
        orphan = self.root / "orphan-evidence"

        def no_orphans(host):
            self.assertIs(host, self.host)
            return not orphan.exists()

        with self.child_holding_lock() as child:
            previous = self.lock_path.stat()
            orphan.touch()
            child.kill()
            child.wait(timeout=5)

        with self.assertRaisesRegex(HostLockError, "orphan cleanup"), self.acquire(no_orphans):
            self.fail("Kernel lock release does not establish workload teardown")
        self.assertTrue(os.path.samestat(previous, self.lock_path.stat()))

        orphan.unlink()
        with self.acquire(no_orphans):
            self.assertTrue(os.path.samestat(previous, self.lock_path.stat()))

    def test_unknown_or_failed_orphan_probe_cannot_admit(self):
        for probe in (Mock(return_value=None), Mock(side_effect=OSError("probe unavailable"))):
            with self.subTest(probe=probe), self.assertRaises(HostLockError), self.acquire(probe):
                self.fail("Unknown cleanup state must close admission")
        with self.acquire():
            self.assertEqual(stat.S_IMODE(self.lock_path.stat().st_mode), 0o600)

    def test_rejects_wrong_target_and_relative_or_missing_directories(self):
        wrong_target = Platform.LINUX_X64 if self.host is Host.MAC else Platform.MACOS
        with self.assertRaises(HostLockError), self.acquire(target=wrong_target):
            self.fail("A different physical host cannot acquire this lock")
        for directory in (
            Path("relative"),
            self.root / "missing",
            self.root / "invalid\0",
            self.directory / "..",
        ):
            with self.subTest(directory=directory), self.assertRaises(HostLockError), self.acquire(
                directory=directory
            ):
                self.fail("Unsafe directory was accepted")

    def test_rejects_symbolic_link_paths_and_writable_ancestors(self):
        linked = self.root / "linked"
        linked.symlink_to(self.directory, target_is_directory=True)
        nested = self.directory / "nested"
        nested.mkdir(mode=0o700)
        self.directory.chmod(0o777)
        for directory in (linked, linked / "nested", nested, self.directory):
            with self.subTest(directory=directory), self.assertRaises(HostLockError), self.acquire(
                directory=directory
            ):
                self.fail("Untrusted directory path was accepted")

    def test_rejects_nonprivate_hard_linked_or_nonregular_lock_entries(self):
        destination = self.root / "destination"
        destination.touch(mode=0o600)
        for kind in ("symlink", "hardlink", "directory", "fifo", "public"):
            with self.subTest(kind=kind):
                if kind == "symlink":
                    self.lock_path.symlink_to(destination)
                elif kind == "hardlink":
                    os.link(destination, self.lock_path)
                elif kind == "directory":
                    self.lock_path.mkdir(mode=0o700)
                elif kind == "fifo":
                    os.mkfifo(self.lock_path, 0o600)
                else:
                    self.lock_path.touch(mode=0o600)
                    self.lock_path.chmod(0o644)

                with self.assertRaises(HostLockError), self.acquire():
                    self.fail("Unsafe lock entry was accepted")
                if kind == "directory":
                    self.lock_path.rmdir()
                else:
                    self.lock_path.unlink()

    def test_rejects_lock_or_directory_replacement_during_orphan_check(self):
        def replace_file(host):
            self.lock_path.rename(self.directory / "removed")
            self.lock_path.touch(mode=0o600)
            return True

        with self.assertRaisesRegex(HostLockError, "entry was replaced"), self.acquire(replace_file):
            self.fail("Another inode was substituted for the lock")

        def replace_directory(host):
            self.directory.rename(self.root / "previous")
            self.directory.mkdir(mode=0o700)
            return True

        with self.assertRaisesRegex(HostLockError, "directory was replaced"), self.acquire(
            replace_directory
        ):
            self.fail("Another directory was substituted for the lock")
