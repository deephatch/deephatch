"""Fail closed unless the same GNOME Shell manages the WebView smoke."""

import unittest
from unittest.mock import Mock, patch

import run_gnome_smoke as smoke


class GnomeSmokeTests(unittest.TestCase):
    def test_shell_identity_requires_matching_bus_pid_x11_manager_and_version(self):
        ready = [
            "(uint32 10,)",
            "_NET_SUPPORTING_WM_CHECK(WINDOW): window id # 0x400006",
            '_NET_WM_NAME(UTF8_STRING) = "GNOME Shell"',
            "(<'46.0'>,)",
        ]
        with patch.object(smoke, "query", side_effect=ready):
            self.assertEqual(smoke.shell_version(10), ready[-1])
        for index, other in enumerate(["(uint32 11,)", "", '"Mutter"', ""]):
            with self.subTest(index=index):
                outputs = ready.copy()
                outputs[index] = other
                with patch.object(smoke, "query", side_effect=outputs):
                    self.assertIsNone(smoke.shell_version(10))

    @patch.object(smoke.run_desktop_smoke, "main")
    @patch.object(smoke, "shell_version")
    @patch("builtins.print")
    def test_real_probe_required_between_checks(self, output, version, preview):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        version.side_effect = ["46", "46", "46", None]
        smoke.verify(shell)
        preview.assert_called_once_with(["--offline"])
        with self.assertRaisesRegex(SystemExit, "lost"):
            smoke.verify(shell)

    @patch.object(smoke.run_desktop_smoke, "main")
    @patch.object(smoke, "shell_version", return_value=None)
    def test_timeout_and_early_exit_never_start_preview(self, version, preview):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        with patch.object(smoke.time, "monotonic", side_effect=[0, 46]):
            with self.assertRaisesRegex(SystemExit, "ready"):
                smoke.verify(shell)
        shell.poll.return_value = 1
        with self.assertRaisesRegex(SystemExit, "exited"):
            smoke.verify(shell)
        preview.assert_not_called()

    def test_no_start_outside_workflow(self):
        with patch.dict(smoke.os.environ, {}, clear=True), patch.object(smoke.subprocess, "Popen") as start:
            with self.assertRaisesRegex(SystemExit, "isolated"):
                smoke.main()
            start.assert_not_called()
