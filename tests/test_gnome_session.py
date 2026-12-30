"""Disposable fixtures only. Never start a bus, display or compositor."""

import errno
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import gnome_session


@unittest.skipUnless(os.name == "posix", "Hosted Linux session wrapper")
class SessionTests(unittest.TestCase):
    def exercise(self, status, release):
        with tempfile.TemporaryDirectory() as folder:
            outside = Path(folder) / "outside"
            outside.touch()
            sessions = []

            def probe(command, *, env):
                home = Path(env["HOME"])
                sessions.append(home)
                self.assertEqual(home.parent, Path(folder))
                runtime = home / "runtime"
                self.assertEqual(env["XDG_RUNTIME_DIR"], str(runtime))
                for directory in (home, runtime):
                    self.assertEqual(directory.stat().st_mode & 0o777, 0o700)
                (home / "link").symlink_to(outside)
                (runtime / "doc").mkdir()
                (runtime / "doc" / "sentinel").touch()
                return subprocess.CompletedProcess(command, status)

            def portal_exit(delay):
                marker = sessions[0] / "runtime/doc/sentinel"
                self.assertTrue(marker.exists())
                if release:
                    marker.unlink()

            mount = gnome_session.mount_id if sys.platform == "linux" else lambda fd: 1
            with (
                patch.object(gnome_session, "mount_id", mount),
                patch.object(tempfile, "tempdir", folder),
                patch.object(subprocess, "run", probe),
                patch("time.sleep", side_effect=portal_exit) as sleep,
                patch("sys.stderr"),
            ):
                result = gnome_session.main(["fake-probe"])
            self.assertEqual(len(sessions), 1)
            self.assertTrue(outside.exists())
            self.assertEqual(sessions[0].exists(), not release)
            self.assertEqual(sleep.call_count, 1 if release else 20)
            return result

    def test_portal_delayed_teardown(self):
        self.assertEqual(self.exercise(0, True), 0)

    def test_persistent_portal_fails_closed_and_preserves_probe_error(self):
        self.assertNotEqual(self.exercise(0, False), 0)
        self.assertEqual(self.exercise(37, False), 37)

    def test_other_mount_is_not_enumerated(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "child").mkdir()
            fd = os.open(folder, os.O_DIRECTORY)
            try:
                with (
                    patch.object(gnome_session, "mount_id", return_value=2),
                    patch.object(os, "listdir", wraps=os.listdir) as listed,
                    self.assertRaises(OSError) as failure,
                ):
                    gnome_session.empty(fd, 1)
                self.assertEqual(failure.exception.errno, errno.EBUSY)
                listed.assert_called_once_with(fd)
            finally:
                os.close(fd)
