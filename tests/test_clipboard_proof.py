"""Exercise the disposable-runner boundary without loading any clipboard API."""

import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
PROBES = ROOT / "dev" / "clipboard"


class ClipboardProofTests(unittest.TestCase):
    def test_eager_windows_text_formats_match(self):
        fixture = runpy.run_path(str(PROBES / "hosted.py"))["windows_text_formats"]
        formats = dict(fixture())
        self.assertEqual(set(formats), {1, 7, 13, 16})
        for fmt, encoding in ((1, "cp1252"), (7, "cp437"), (13, "utf-16-le")):
            self.assertEqual(formats[fmt].decode(encoding), "Synthetic DeepHatch fixture\0")
        self.assertEqual(formats[16], (0x0409).to_bytes(4, "little"))

    def test_windows_write_rejects_any_close_transition(self):
        verify = runpy.run_path(str(PROBES / "hosted.py"))["verify_closed_write"]
        self.assertEqual(verify(12, 12, 42, 42), 12)
        for args in ((12, 13, 42, 42), (12, 12, 42, 43), (0, 0, 42, 42), (12, 12, 42, None)):
            with self.subTest(args=args), self.assertRaises(RuntimeError):
                verify(*args)

    def test_hosted_gate_requires_every_condition(self):
        gate = runpy.run_path(str(PROBES / "hosted.py"))["check_runner"]
        for platform in ("Windows", "Linux"):
            valid = {
                "GITHUB_ACTIONS": "true",
                "GITHUB_REPOSITORY": "deephatch/deephatch",
                "DEEPHATCH_RUNNER_TYPE": "github-hosted",
                "RUNNER_OS": platform,
                "DEEPHATCH_CLIPBOARD_PROOF": "hosted-synthetic",
            }
            with patch.dict(os.environ, valid, clear=True):
                gate(platform)
                for key, value in valid.items():
                    with self.subTest(platform=platform, key=key):
                        del os.environ[key]
                        with self.assertRaises(RuntimeError):
                            gate(platform)
                        os.environ[key] = "self-hosted"
                        with self.assertRaises(RuntimeError):
                            gate(platform)
                        os.environ[key] = value

    def test_probes_abort_before_platform_initialization(self):
        for name in ("win32_probe.py", "gtk_probe.py"):
            with self.subTest(probe=name):
                env = os.environ.copy()
                env.pop("DEEPHATCH_CLIPBOARD_PROOF", None)
                result = subprocess.run(
                    [sys.executable, "-I", "-B", str(PROBES / name)],
                    capture_output=True, text=True, timeout=10, env=env,
                )
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("Synthetic clipboard proof failed", result.stderr)

    def test_proof_workflow_is_read_only_and_pinned(self):
        workflow = (ROOT / ".github/workflows/clipboard-proof.yml").read_text()
        self.assertEqual(re.findall(r"runs-on: (.+)", workflow), ["windows-2025", "ubuntu-24.04"])
        self.assertIn("permissions:\n  contents: read", workflow)
        self.assertNotIn("pull_request", workflow)
        self.assertNotIn("secrets.", workflow)
        self.assertEqual(workflow.count("persist-credentials: false"), 2)
        self.assertEqual(workflow.count("DEEPHATCH_RUNNER_TYPE: ${{ runner.environment }}"), 4)
        self.assertIn("xvfb-run -a /usr/bin/python3 -I -B dev/clipboard/gtk_probe.py", workflow)
        self.assertIn("xvfb-run -a dbus-run-session -- /usr/bin/python3 -B tests/run_gnome_smoke.py --clipboard", workflow)
        self.assertEqual(workflow.count("/usr/bin/python3 -I -B tests/gnome_session.py "), 2)
        self.assertIn("GSETTINGS_BACKEND: memory", workflow)
        self.assertIn("unset DISPLAY XAUTHORITY DBUS_SESSION_BUS_ADDRESS", workflow)
        self.assertIn("dbus-run-session -- /usr/bin/python3 -B tests/run_gnome_smoke.py --clipboard-wayland", workflow)
        self.assertIn("GDK_BACKEND: wayland", workflow)
        self.assertNotIn("continue-on-error", workflow)
        actions = re.findall(r"uses: (\S+)", workflow)
        self.assertEqual(len(actions), 3)
        for action in actions:
            self.assertRegex(action, r"^actions/(checkout|setup-python)@[a-f0-9]{40}$")

    def test_observers_have_no_payload_reads_or_general_mac_board(self):
        windows = (PROBES / "win32_probe.py").read_text()
        self.assertNotIn("GetClipboardData", windows)
        gtk = (PROBES / "gtk_probe.py").read_text()
        self.assertNotIn("board.read", gtk)
        self.assertNotIn("set_content(None)", gtk)
        mac = (PROBES / "named.swift").read_text()
        self.assertNotIn(".general", mac)
        self.assertIn('NSPasteboard.Name("org.deephatch.proof." + id.uuidString)', mac)

    def test_wayland_writers_require_focused_escape_pair_before_publishing(self):
        from unittest.mock import Mock

        gesture = runpy.run_path(str(PROBES / "hosted.py"))["await_write_gesture"]

        def run(events):
            window, controller = Mock(), Mock()
            window.is_active.return_value = True
            callbacks = {}
            controller.connect.side_effect = callbacks.__setitem__

            def request():
                window.add_controller.assert_called_once_with(controller)
                for event, key, focused in events:
                    window.is_active.return_value = focused
                    callbacks[event](controller, key, 0, 0)

            def wait(condition, stage):
                if not condition():
                    raise RuntimeError(stage)

            try:
                gesture(window, controller, 1, request, wait)
            finally:
                window.remove_controller.assert_called_once_with(controller)

        press = ("key-pressed", 1, True)
        release = ("key-released", 1, True)
        run([press, release])
        for invalid in ([], [press], [release], [release, press],
                        [("key-pressed", 2, True), release],
                        [("key-pressed", 1, False), release],
                        [press, ("key-released", 1, False)]):
            with self.subTest(invalid=invalid), self.assertRaises(RuntimeError):
                run(invalid)
