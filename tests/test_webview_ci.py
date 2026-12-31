"""Keep hosted runtime evidence separate from compilation and JS probe tests."""

import re
import tomllib
import unittest
from pathlib import Path


WORKFLOW = (Path(__file__).resolve().parents[1] / ".github/workflows/desktop-preview.yml").read_text(
    encoding="utf-8"
)


class HostedWebviewTests(unittest.TestCase):
    def test_runtime_smokes_run_after_shell_build_with_pinned_tools(self):
        self.assertIn("name: Desktop build (${{ matrix.os }})", WORKFLOW)
        self.assertIn("os: [ubuntu-24.04, macos-26, windows-2025]", WORKFLOW)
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

    def test_synthetic_native_lifecycle_runs_on_every_desktop_target(self):
        _, tail = WORKFLOW.split("      - name: Test synthetic native lifecycle without a running desktop\n")
        step = tail.split("      - name: ", 1)[0]
        self.assertEqual(step.strip(), (
            "run: cargo +1.100.1 test --manifest-path src-tauri/Cargo.toml "
            "--locked --lib --features native-local-host"
        ))

    def test_single_line_commands_do_not_end_in_a_yaml_mapping_indicator(self):
        # An unquoted Rust test filter ending in :: prevents any job from starting.
        self.assertNotRegex(WORKFLOW, r"(?m)^[ \t]*run:[ \t]+.*:[ \t]*$")

    def test_win32_proof_is_an_isolated_windows_test(self):
        _, tail = WORKFLOW.split("      - name: Check isolated Windows session notifications\n")
        self.assertEqual(tail.split("      - name: ", 1)[0].strip(), (
            "if: runner.os == 'Windows'\n"
            "        timeout-minutes: 3\n"
            "        run: cargo +1.100.1 test --manifest-path dev/windows-session/Cargo.toml "
            "--locked --features native-proof --test session"
        ))
        for filename in ("src-tauri/Cargo.toml", "src-tauri/native-live/Cargo.toml"):
            manifest = (Path(__file__).resolve().parents[1] / filename).read_text()
            self.assertNotIn("windows-session", manifest)
            self.assertIn('unsafe_code = "forbid"', manifest)

    def test_windows_sample_is_opt_in_and_reuses_pinned_sources(self):
        root = Path(__file__).resolve().parents[1]
        sample = root / "dev/windows-session"
        desktop = root / "src-tauri"
        manifest = tomllib.loads((sample / "Cargo.toml").read_text())
        self.assertNotIn("default", manifest["features"])
        self.assertEqual(manifest["bin"][0]["required-features"], ["sample"])
        self.assertEqual(manifest["target"]["cfg(windows)"]["dependencies"], {
            "deephatch-desktop": {"path": "../../src-tauri", "optional": True,
                                   "features": ["win-observer-host"]},
        })
        host = tomllib.loads((desktop / "Cargo.toml").read_text())
        self.assertEqual(host["features"]["win-observer-host"], ["native-demo"])
        self.assertNotIn("win-observer-host", host["features"]["default"])

        def sources(folder):
            return {(p["name"], p["version"], p["source"], p["checksum"])
                    for p in tomllib.loads((folder / "Cargo.lock").read_text())["package"]
                    if "source" in p}
        self.assertFalse(sources(sample) - sources(desktop))
        self.assertIn("if: runner.os == 'Windows'\n"
                      "        run: cargo +1.100.1 build --manifest-path dev/windows-session/Cargo.toml "
                      "--target-dir src-tauri/target --locked --features sample --bin windows-sample\n", WORKFLOW)
        self.assertIn("if: runner.os == 'Windows'\n"
                      "        run: 'cargo +1.100.1 test --manifest-path src-tauri/Cargo.toml "
                      "--locked --lib --features win-observer-host'\n", WORKFLOW)

    def test_gnome_observer_is_tested_without_a_bus(self):
        _, tail = WORKFLOW.split("      - name: Test GNOME event decoding and revocation without connecting to logind\n")
        self.assertEqual(tail.split("      - name: ", 1)[0].strip(), (
            "if: runner.os == 'Linux'\n"
            "        run: 'cargo +1.100.1 test --manifest-path src-tauri/Cargo.toml "
            "--locked --lib --features gnome-session native_demo::gnome::'"
        ))

    def test_gnome_local_observer_builds_without_sdk_or_desktop(self):
        _, tail = WORKFLOW.split("      - name: Test GNOME local admission without a bus or backend\n")
        self.assertEqual(tail.split("      - name: ", 1)[0].strip(), (
            "if: runner.os == 'Linux'\n"
            "        run: cargo +1.100.1 test --manifest-path src-tauri/Cargo.toml "
            "--locked --offline --lib --features gnome-local-session"
        ))

    def test_gnome_probe_has_private_home_bus_and_display(self):
        _, tail = WORKFLOW.split("sudo apt-get install -y --no-install-recommends gnome-shell", 1)
        step = tail.split("      - name: Run the locked WebView2", 1)[0]
        for expected in (
            "if: runner.os == 'Linux'", "timeout-minutes: 4", "RUSTUP_TOOLCHAIN: '1.100.1'",
            "XDG_SESSION_TYPE: x11", "GSETTINGS_BACKEND: memory",
            "unset XDG_CONFIG_HOME XDG_CACHE_HOME XDG_DATA_HOME WAYLAND_DISPLAY SESSION_MANAGER",
            "/usr/bin/python3 -I -B tests/gnome_session.py xvfb-run -a dbus-run-session -- python -B tests/run_gnome_smoke.py",
        ):
            self.assertIn(expected, step)
        self.assertNotIn("sudo", step)

    def test_linux_sample_lane_uses_locked_offline_graphs_after_existing_smokes(self):
        before, step = WORKFLOW.split("      - name: Test offline sample and synthetic imports\n")
        step = step.split("      - name: ", 1)[0]
        self.assertIn("node --test tests/test_native_demo.cjs", before)
        self.assertIn("tests/run_gnome_smoke.py", before)
        self.assertIn("tests/run_desktop_smoke.py --offline", before)
        self.assertIn("        if: runner.os == 'Linux'\n", step)
        self.assertIn("CARGO_TARGET_DIR: ${{ github.workspace }}/src-tauri/target", step)
        commands = [line.strip() for line in step.split("        run: |\n", 1)[1].splitlines()]
        host = "src-tauri/Cargo.toml"
        wrapper = "src-tauri/sample-import/Cargo.toml"
        self.assertEqual(commands, [
            f"cargo +1.100.1 fmt --manifest-path {wrapper} --check",
            f"cargo +1.100.1 fetch --manifest-path {host} --locked --target x86_64-unknown-linux-gnu",
            f"cargo +1.100.1 fetch --manifest-path {wrapper} --locked --target x86_64-unknown-linux-gnu",
            f"cargo +1.100.1 test --manifest-path {host} --locked --offline --features native-demo",
            f"cargo +1.100.1 test --manifest-path {host} --locked --offline --features sample-import-host",
            f"cargo +1.100.1 test --manifest-path {wrapper} --locked --offline --features sample-import",
            f"cargo +1.100.1 build --manifest-path {wrapper} --locked --offline --features sample-import",
        ])

    def test_archive_smoke_uses_fresh_hosted_gnome_after_offline_wrapper_build(self):
        before, step = WORKFLOW.split("      - name: Verify fictional archive readback under GNOME Shell\n")
        self.assertIn("--locked --offline --features sample-import\n", before)
        self.assertIn("if: runner.os == 'Linux'", step)
        for item in ("timeout-minutes: 4", "RUSTUP_TOOLCHAIN: '1.100.1'",
                     "CARGO_TARGET_DIR: ${{ github.workspace }}/src-tauri/target",
                     "DEEPHATCH_RUNNER_TYPE: ${{ runner.environment }}",
                     "GDK_BACKEND: x11", "XDG_SESSION_TYPE: x11", "GSETTINGS_BACKEND: memory",
                     "unset XDG_CONFIG_HOME XDG_CACHE_HOME XDG_DATA_HOME WAYLAND_DISPLAY SESSION_MANAGER",
                     "/usr/bin/python3 -I -B tests/gnome_session.py xvfb-run -a dbus-run-session -- "
                     "python -B tests/run_gnome_smoke.py --archive"):
            self.assertIn(item, step)
