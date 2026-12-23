import platform
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock

from ci.admission import AdmissionDenied, admitted_attempt, recover_host
from ci.host_lock import HostLockError
from ci.policy import AdvouraSignal, Host, HostHealth, Platform


TARGETS = {
    "Darwin": (Host.MAC, Platform.MACOS, Platform.LINUX_ARM64, Host.ACER),
    "Linux": (Host.ACER, Platform.LINUX_X64, Platform.WINDOWS_X64, Host.MAC),
}

TRY_ADMISSION = """
import sys
import time
from ci.admission import AdmissionDenied, admitted_attempt
from ci.host_lock import HostBusy
from ci.policy import AdvouraSignal, HostHealth, Platform, HOST_FOR_PLATFORM

def read_signals(target):
    now = time.monotonic()
    return AdvouraSignal(now, 0, 0, True), HostHealth(
        HOST_FOR_PLATFORM[target], now, True, False, True, True
    )

try:
    with admitted_attempt(sys.argv[1], Platform(sys.argv[2]),
                          verify_no_orphans=lambda host: True,
                          read_signals=read_signals, verify_cleanup=lambda lease: True):
        if sys.argv[3] == "crash":
            import os
            os._exit(9)
except HostBusy:
    print("busy")
except AdmissionDenied as exc:
    print(str(exc))
else:
    print("admitted")
"""


@unittest.skipUnless(platform.system() in TARGETS, "Mac or Linux POSIX lock required")
class AdmissionTests(unittest.TestCase):
    def setUp(self):
        self.host, self.native, self.alternate, self.other_host = TARGETS[platform.system()]
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name).resolve(strict=True) / "locks"
        self.directory.mkdir(mode=0o700)
        self.marker = self.directory / f"deephatch-ci-{self.host.value}.cleanup-required"
        self.now = 100.0
        self.verify_no_orphans = Mock(return_value=True)
        self.verify_cleanup = Mock(return_value=True)

    def signal(self, *, at=None, complete=True, queued=0, host=None, pressure=False):
        at = self.now if at is None else at
        return AdvouraSignal(at, queued, 0, complete), HostHealth(
            self.host if host is None else host, at, True, pressure, True, True
        )

    def attempt(self, read_signals=None, *, target=None):
        return admitted_attempt(
            self.directory,
            self.native if target is None else target,
            verify_no_orphans=self.verify_no_orphans,
            read_signals=(lambda target: self.signal()) if read_signals is None else read_signals,
            verify_cleanup=self.verify_cleanup,
            clock=lambda: self.now,
        )

    def child(self, *, crash=False):
        return subprocess.run(
            [
                sys.executable, "-B", "-c", TRY_ADMISSION, str(self.directory),
                self.alternate.value, "crash" if crash else "check",
            ],
            capture_output=True, timeout=5, text=True,
        )

    def recover(self, verify_cleanup=lambda host: True):
        recover_host(
            self.directory,
            self.native,
            verify_no_orphans=self.verify_no_orphans,
            verify_cleanup=verify_cleanup,
        )

    def test_other_process_is_excluded_from_sampling_through_verified_cleanup(self):
        def assert_busy():
            child = self.child()
            self.assertEqual(child.returncode, 0, child.stderr)
            self.assertEqual(child.stdout.strip(), "busy")

        def read_signals(target):
            self.verify_no_orphans.assert_called_once_with(self.host)
            self.assertIs(target, self.native)
            assert_busy()
            return self.signal()

        def verify_cleanup(lease):
            self.assertIs(lease.platform, self.native)
            assert_busy()
            return True

        self.verify_cleanup.side_effect = verify_cleanup
        with self.attempt(read_signals) as attempt:
            assert_busy()
            attempt.record_result(passed=True)
            self.assertFalse(attempt.accepted)
        self.assertTrue(attempt.accepted)
        self.assertEqual(self.child().stdout.strip(), "admitted")
        with self.assertRaises(AdmissionDenied):
            attempt.recheck()

    def test_no_orphan_proof_prevents_signal_sampling(self):
        reader = Mock()
        self.verify_no_orphans.return_value = False
        with self.assertRaises(HostLockError), self.attempt(reader):
            self.fail("Unknown orphan status admitted a workload")
        reader.assert_not_called()
        self.verify_cleanup.assert_not_called()

    def test_initial_evidence_must_be_complete_fresh_and_for_this_host(self):
        for signal in (
            self.signal(at=self.now - 1),
            self.signal(complete=False),
            self.signal(queued=1),
            self.signal(host=self.other_host),
            self.signal(pressure=True),
            (None, None),
        ):
            with self.subTest(signal=signal), self.assertRaises(AdmissionDenied), self.attempt(
                lambda target: signal
            ):
                self.fail("Unsafe evidence admitted a workload")
        self.verify_cleanup.assert_not_called()

    def test_probe_exception_or_loss_revokes_and_discards_a_result(self):
        for unavailable in (OSError("signal unavailable"), (None, None)):
            with self.subTest(unavailable=unavailable):
                read_signals = Mock(return_value=self.signal())
                with self.attempt(read_signals) as attempt:
                    attempt.record_result(passed=True)
                    self.now += 1
                    read_signals.side_effect = [unavailable, self.signal()]
                    with self.assertRaises(AdmissionDenied):
                        attempt.recheck()
                self.assertFalse(attempt.accepted)

    def test_exception_in_caller_still_verifies_cleanup(self):
        with self.assertRaisesRegex(ValueError, "caller failed"):
            with self.attempt() as attempt:
                attempt.record_result(passed=True)
                raise ValueError("caller failed")
        self.assertFalse(attempt.accepted)
        self.verify_cleanup.assert_called_once_with(attempt.lease)
        self.assertEqual(self.child().stdout.strip(), "admitted")

    def test_caught_duplicate_result_invalidates_the_attempt(self):
        for original, duplicate in ((False, True), (True, True), (True, False)):
            with self.subTest(original=original, duplicate=duplicate):
                with self.attempt() as attempt:
                    attempt.record_result(passed=original)
                    with self.assertRaisesRegex(AdmissionDenied, "only one result"):
                        attempt.record_result(passed=duplicate)
                self.assertFalse(attempt.accepted)

    def test_cleanup_exception_leaves_a_hold_seen_by_another_process(self):
        self.verify_cleanup.side_effect = OSError("cleanup unverified")
        with self.assertRaisesRegex(AdmissionDenied, "Host recovery"), self.attempt() as attempt:
            attempt.record_result(passed=True)
        self.assertFalse(attempt.accepted)
        self.assertIn("requires verified host recovery", self.child().stdout)
        with self.assertRaises(AdmissionDenied):
            self.recover(verify_cleanup=lambda host: False)
        self.assertIn("requires verified host recovery", self.child().stdout)
        self.recover()
        self.assertEqual(self.child().stdout.strip(), "admitted")

    def test_missing_marker_blocks_success_and_reinstates_the_hold(self):
        with self.assertRaisesRegex(AdmissionDenied, "hold disappeared"), self.attempt() as attempt:
            attempt.record_result(passed=True)
            self.marker.unlink()
        self.assertFalse(attempt.accepted)
        self.assertTrue(self.marker.is_file())
        self.assertIn("requires verified host recovery", self.child().stdout)
        self.recover()
        self.recover()

    def test_replaced_marker_blocks_success_and_is_left_for_explicit_recovery(self):
        def replace_marker(lease):
            self.marker.unlink()
            self.marker.touch(mode=0o600)
            return True

        self.verify_cleanup.side_effect = replace_marker
        with self.assertRaisesRegex(AdmissionDenied, "hold was replaced"), self.attempt() as attempt:
            attempt.record_result(passed=True)
        self.assertFalse(attempt.accepted)
        self.assertTrue(self.marker.is_file())
        self.assertIn("requires verified host recovery", self.child().stdout)
        self.recover()
        self.assertFalse(self.marker.exists())

    def test_late_cleanup_holds_even_with_a_positive_proof(self):
        with self.assertRaisesRegex(AdmissionDenied, "Host recovery"), self.attempt():
            self.now += 16
        self.assertIn("requires verified host recovery", self.child().stdout)

    def test_controller_crash_requires_explicit_recovery_after_kernel_unlock(self):
        self.assertEqual(self.child(crash=True).returncode, 9)
        self.assertIn("requires verified host recovery", self.child().stdout)
        self.recover()
        self.assertEqual(self.child().stdout.strip(), "admitted")
