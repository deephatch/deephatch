"""Keep hosted runtime evidence separate from compilation and JS probe tests."""

import re
import unittest
from pathlib import Path


WORKFLOW = (Path(__file__).resolve().parents[1] / ".github/workflows/desktop-preview.yml").read_text(
    encoding="utf-8"
)


class HostedWebviewTests(unittest.TestCase):
    def test_runtime_smokes_run_after_shell_build_with_pinned_tools(self):
        self.assertIn("name: Desktop build (${{ matrix.os }})", WORKFLOW)
        self.assertIn("os: [ubuntu-24.04, macos-15, windows-2025]", WORKFLOW)
        self.assertIn("permissions:\n  contents: read", WORKFLOW)
        self.assertIn("persist-credentials: false", WORKFLOW)
        self.assertRegex(WORKFLOW, r"actions/setup-python@[a-f0-9]{40}\b")
        before, tail = WORKFLOW.split("--locked --features shell-smoke\n", 1)
        self.assertIn("npm run build", before)
        self.assertIn("node --test tests/test_native_demo.cjs", before)
        for package in ("xvfb", "xauth", "dbus-x11"):
            self.assertIn(package, before)
        steps = [block for block in tail.split("      - name: ") if "run_desktop_smoke.py" in block]
        self.assertEqual(len(steps), 2)
        for platform, command in (
            ("Linux", "xvfb-run -a dbus-run-session -- python"),
            ("Windows", "python"),
        ):
            with self.subTest(platform=platform):
                step, = [block for block in steps if f"if: runner.os == '{platform}'" in block]
                self.assertIn("RUSTUP_TOOLCHAIN: '1.100.1'", step)
                self.assertIn(f"run: {command} -B tests/run_desktop_smoke.py --offline\n", step)
        self.assertNotRegex(WORKFLOW, re.compile(
            r"continue-on-error|--no-sandbox|disable.*sandbox|\|\|\s*true|native-live",
            re.IGNORECASE,
        ))

    def test_gnome_probe_has_private_home_bus_and_display(self):
        _, tail = WORKFLOW.split("sudo apt-get install -y --no-install-recommends gnome-shell", 1)
        step = tail.split("      - name: Run the locked WebView2", 1)[0]
        for expected in (
            "if: runner.os == 'Linux'", "timeout-minutes: 4", "RUSTUP_TOOLCHAIN: '1.100.1'",
            "XDG_SESSION_TYPE: x11", "GSETTINGS_BACKEND: memory", "session=$(mktemp -d)",
            'export HOME="$session" XDG_RUNTIME_DIR="$session/runtime"',
            'mkdir -m 700 "$XDG_RUNTIME_DIR"',
            "xvfb-run -a dbus-run-session -- python -B tests/run_gnome_smoke.py",
        ):
            self.assertIn(expected, step)
        self.assertNotIn("sudo", step)
