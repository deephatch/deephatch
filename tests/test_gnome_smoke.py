"""Fail closed unless the same GNOME Shell manages the WebView smoke."""

import os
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

    @patch.object(smoke, "shell_version", side_effect=["46", "46", "46", None])
    @patch.object(smoke.run_desktop_smoke, "main")
    @patch.object(smoke.subprocess, "run")
    @patch("builtins.print")
    def test_clipboard_requires_same_shell_and_successful_gtk_probe(self, output, run, preview, version):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        smoke.verify(shell, clipboard=True)
        run.assert_called_once_with(
            [smoke.sys.executable, "-I", "-B", str(smoke.CLIPBOARD / "gtk_probe.py")],
            check=True, timeout=30,
        )
        with self.assertRaisesRegex(SystemExit, "lost"):
            smoke.verify(shell, clipboard=True)
        version.side_effect = ["46"]
        run.side_effect = smoke.subprocess.CalledProcessError(1, "gtk_probe.py")
        with self.assertRaises(smoke.subprocess.CalledProcessError):
            smoke.verify(shell, clipboard=True)
        preview.assert_not_called()

    def test_clipboard_guard_precedes_shell_start(self):
        env = {
            "GITHUB_ACTIONS": "true", "DISPLAY": ":99", "XDG_RUNTIME_DIR": "/tmp/test/runtime",
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/tmp/test/bus",
            "GITHUB_REPOSITORY": "deephatch/deephatch", "DEEPHATCH_RUNNER_TYPE": "github-hosted",
            "RUNNER_OS": "Linux", "DEEPHATCH_CLIPBOARD_PROOF": "hosted-synthetic",
            "HOME": "/tmp/test", "GDK_BACKEND": "x11", "XDG_SESSION_TYPE": "x11",
            "XDG_CURRENT_DESKTOP": "GNOME", "GSETTINGS_BACKEND": "memory",
            "XAUTHORITY": "/tmp/xvfb-run.test/Xauthority",
        }
        with patch.dict(os.environ, env, clear=True), patch.object(smoke.subprocess, "Popen") as start:
            for key, value in env.items():
                with self.subTest(key=key):
                    del os.environ[key]
                    with self.assertRaises((RuntimeError, SystemExit)):
                        smoke.main(["--clipboard"])
                    os.environ[key] = value
            start.assert_not_called()
            with patch.object(smoke, "verify") as verify:
                smoke.main(["--clipboard"])
                start.assert_called_once_with(["gnome-shell"])
                verify.assert_called_once_with(start.return_value.__enter__.return_value, clipboard=True, wayland=False, archive=False)

    @patch.object(smoke, "query")
    def test_wayland_requires_same_socket_and_bus_owner(self, query):
        query.side_effect = ["(uint32 11,)", "(uint32 10,)", "(uint32 10,)", "(<'46.0'>,)"]
        with patch.object(smoke, "wayland_peer", side_effect=[11, 10]):
            self.assertIsNone(smoke.shell_version(10, wayland=True))
            self.assertIsNone(smoke.shell_version(10, wayland=True))
            self.assertEqual(smoke.shell_version(10, wayland=True), "(<'46.0'>,)")
        self.assertTrue(all(call.args[0] == "gdbus" for call in query.call_args_list))

    @patch.object(smoke, "shell_version", side_effect=["46", "47"])
    @patch.object(smoke, "wayland_probe")
    @patch("builtins.print")
    def test_wayland_fails_on_shell_change_after_probe(self, output, run, version):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        with self.assertRaisesRegex(SystemExit, "lost"):
            smoke.verify(shell, clipboard=True, wayland=True)
        run.assert_called_once_with(shell, [
            smoke.sys.executable, "-I", "-B", str(smoke.CLIPBOARD / "gtk_probe.py"),
        ], "46")
        self.assertEqual(version.call_count, 2)

    @patch.object(smoke, "private_keyboard")
    @patch.object(smoke.subprocess, "Popen")
    @patch.object(smoke.select, "select", return_value=([1], [], []))
    @patch.object(smoke, "shell_version")
    @patch("builtins.print")
    def test_focus_cycle_requires_request_and_live_compositor(self, output, version, ready, start, keyboard):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        probe = start.return_value.__enter__.return_value
        probe.poll.return_value = None
        gesture, cycle = Mock(), Mock()
        keyboard.return_value.__enter__.return_value = gesture, cycle
        probe.stdout.read.return_value = b""
        with self.assertRaisesRegex(SystemExit, "request"):
            smoke.wayland_probe(shell, ["probe"], "46")
        probe.stdout.read.return_value = b"F"
        with self.assertRaisesRegex(SystemExit, "request"):
            smoke.wayland_probe(shell, ["probe"], "46")
        probe.stdout.read.return_value = b"I"
        version.return_value = None
        with self.assertRaisesRegex(SystemExit, "Lost"):
            smoke.wayland_probe(shell, ["probe"], "46")
        gesture.assert_not_called()
        cycle.assert_not_called()
        version.side_effect = ["46", None]
        probe.stdout.read.side_effect = [b"I", b"R"]
        with self.assertRaisesRegex(SystemExit, "Lost"):
            smoke.wayland_probe(shell, ["probe"], "46")
        gesture.assert_called_once_with()
        cycle.assert_not_called()
        gesture.reset_mock()
        version.side_effect = None
        version.return_value = "46"
        probe.stdout.read.side_effect = [b"I", b"R", b""]
        with self.assertRaisesRegex(SystemExit, "request"):
            smoke.wayland_probe(shell, ["probe"], "46")
        self.assertEqual(gesture.call_count, 2)
        cycle.assert_not_called()
        gesture.reset_mock()
        probe.stdout.read.side_effect = [b"I", b"R", b"F"]
        probe.wait.return_value = 0
        smoke.wayland_probe(shell, ["probe"], "46")
        self.assertEqual(gesture.call_count, 2)
        cycle.assert_called_once_with()
        self.assertEqual(start.call_args.kwargs["env"]["WAYLAND_DISPLAY"], "wayland-deephatch")
        self.assertEqual(start.call_args.kwargs["env"]["DEEPHATCH_SHELL_PID"], "10")
        probe.stdout.read.side_effect = [b"I", b"R", b"F"]
        probe.wait.return_value = 1
        with self.assertRaisesRegex(SystemExit, "verification failed"):
            smoke.wayland_probe(shell, ["probe"], "46")

    def test_wayland_rejects_inherited_displays_and_missing_isolation(self):
        env = {
            "GITHUB_ACTIONS": "true", "XDG_RUNTIME_DIR": "/tmp/test/runtime",
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/tmp/test/bus",
            "GITHUB_REPOSITORY": "deephatch/deephatch", "DEEPHATCH_RUNNER_TYPE": "github-hosted",
            "RUNNER_OS": "Linux", "DEEPHATCH_CLIPBOARD_PROOF": "hosted-synthetic",
            "HOME": "/tmp/test", "GDK_BACKEND": "wayland", "XDG_SESSION_TYPE": "wayland",
            "XDG_CURRENT_DESKTOP": "GNOME", "GSETTINGS_BACKEND": "memory",
        }
        with patch.dict(os.environ, env, clear=True), patch.object(smoke.subprocess, "Popen") as start:
            for key in ("DISPLAY", "WAYLAND_SOCKET", "XAUTHORITY"):
                with self.subTest(key=key), patch.dict(os.environ, {key: "inherited"}):
                    with self.assertRaises(RuntimeError):
                        smoke.main(["--clipboard-wayland"])
            for key, value in env.items():
                with self.subTest(key=key):
                    del os.environ[key]
                    with self.assertRaises(RuntimeError):
                        smoke.main(["--clipboard-wayland"])
                    os.environ[key] = value
            start.assert_not_called()

    def test_wayland_refuses_existing_socket_and_uses_no_x11(self):
        path = Mock()
        path.name = "wayland-deephatch"
        path.exists.side_effect = [True, False]
        path.is_symlink.return_value = False
        guard = {"check_private_wayland": lambda: path}
        with patch.dict(os.environ, {}, clear=True), patch.object(smoke.runpy, "run_path", return_value=guard), \
                patch.object(smoke.subprocess, "Popen") as start, patch.object(smoke, "verify") as verify:
            with self.assertRaisesRegex(SystemExit, "unused"):
                smoke.main(["--clipboard-wayland"])
            start.assert_not_called()
            smoke.main(["--clipboard-wayland"])
            start.assert_called_once_with(["gnome-shell", "--headless", "--wayland", "--no-x11",
                                           "--virtual-monitor", "1280x800", "--wayland-display", path.name])
            verify.assert_called_once_with(start.return_value.__enter__.return_value, clipboard=True, wayland=True, archive=False)

    @patch.object(smoke.time, "sleep")
    def test_keyboard_uses_verified_unique_peer_and_stops_on_failure(self, sleep):
        call = Mock(side_effect=[(":1.4",), (10,), ("/session",), (), (), (), ()])
        with self.assertRaisesRegex(RuntimeError, "probe failed"):
            with smoke.keyboard_session(10, call):
                raise RuntimeError("probe failed")
        calls = [entry.args for entry in call.call_args_list]
        self.assertEqual(calls[1][-1], (":1.4",))
        self.assertTrue(all(args[0] == ":1.4" for args in calls[2:]))
        self.assertEqual([args[3] for args in calls[2:]], [
            "CreateSession", "Start", "NotifyKeyboardKeycode", "NotifyKeyboardKeycode", "Stop",
        ])
        self.assertEqual([args[-1] for args in calls[4:6]], [(1, True), (1, False)])

    def test_keyboard_rejects_wrong_service_owner_before_input(self):
        call = Mock(side_effect=[(":1.4",), (11,)])
        with self.assertRaisesRegex(SystemExit, "owner"):
            with smoke.keyboard_session(10, call):
                self.fail("Unexpected keyboard")
        self.assertEqual(call.call_count, 2)

    @patch.object(smoke.time, "sleep")
    def test_one_fixed_focus_cycle_targets_same_unique_keyboard_session(self, sleep):
        call = Mock(side_effect=[(":1.4",), (10,), ("/session",), (), (), (), (10,), (), (), (), (), ()])
        with smoke.keyboard_session(10, call) as (_, cycle):
            cycle()
        calls = [entry.args for entry in call.call_args_list]
        self.assertEqual(calls[6][-1], (":1.4",))
        self.assertEqual([args[-1] for args in calls[7:11]],
                         [(56, True), (1, True), (1, False), (56, False)])
        for args in calls[7:11]:
            self.assertEqual(args[:2], (":1.4", "/session"))
            self.assertEqual(args[3], "NotifyKeyboardKeycode")
        self.assertEqual(calls[-1][3], "Stop")

    @patch.object(smoke.time, "sleep")
    def test_no_focus_cycle_after_keyboard_owner_change(self, sleep):
        call = Mock(side_effect=[(":1.4",), (10,), ("/session",), (), (), (), (11,), ()])
        with self.assertRaisesRegex(SystemExit, "owner"):
            with smoke.keyboard_session(10, call) as (_, cycle):
                cycle()
        self.assertEqual(call.call_count, 8)
        self.assertEqual(call.call_args.args[3], "Stop")

    @patch.object(smoke.time, "sleep")
    def test_fixed_write_gesture_revalidates_unique_owner(self, sleep):
        call = Mock(side_effect=[(":1.4",), (10,), ("/session",), (), (), (), (10,), (), (), (11,), ()])
        with self.assertRaisesRegex(SystemExit, "owner"):
            with smoke.keyboard_session(10, call) as (gesture, _):
                gesture()
                gesture()
        calls = [entry.args for entry in call.call_args_list]
        self.assertEqual(calls[6][-1], (":1.4",))
        self.assertEqual(calls[9][-1], (":1.4",))
        self.assertEqual([args[-1] for args in calls[7:9]], [(1, True), (1, False)])
        for args in calls[7:9]:
            self.assertEqual(args[:2], (":1.4", "/session"))
            self.assertEqual(args[3], "NotifyKeyboardKeycode")
        self.assertEqual(calls[-1][3], "Stop")

    def test_archive_requires_private_hosted_session_before_shell_start(self):
        env = {
            "GITHUB_ACTIONS": "true", "RUNNER_OS": "Linux", "DEEPHATCH_RUNNER_TYPE": "github-hosted",
            "DISPLAY": ":97", "XAUTHORITY": "/tmp/xvfb-run.test/Xauthority", "GDK_BACKEND": "x11",
            "DBUS_SESSION_BUS_ADDRESS": "unix:path=/tmp/test/bus", "XDG_SESSION_TYPE": "x11",
            "XDG_CURRENT_DESKTOP": "GNOME", "GSETTINGS_BACKEND": "memory",
            "HOME": "/tmp/test", "XDG_RUNTIME_DIR": "/tmp/test/runtime",
        }
        with patch.dict(os.environ, env, clear=True), patch.object(smoke.subprocess, "Popen") as start:
            for key, value in env.items():
                with self.subTest(key=key):
                    del os.environ[key]
                    with self.assertRaises(SystemExit):
                        smoke.main(["--archive"])
                    os.environ[key] = value
            start.assert_not_called()
            with patch.object(smoke, "verify") as verify:
                smoke.main(["--archive"])
                verify.assert_called_once_with(start.return_value.__enter__.return_value,
                                               clipboard=False, wayland=False, archive=True)

    @patch.object(smoke, "archive_probe")
    @patch.object(smoke, "shell_version", side_effect=["46", "47"])
    @patch("builtins.print")
    def test_archive_rejects_shell_change(self, output, version, run):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        with self.assertRaisesRegex(SystemExit, "lost"):
            smoke.verify(shell, archive=True)
        run.assert_called_once_with(shell, "46")

    @patch.object(smoke, "close_overview")
    def test_archive_requires_exact_build_exit_and_native_evidence(self, close):
        import json
        import tempfile

        manifest = smoke.run_desktop_smoke.MANIFEST.parent / "sample-import" / "Cargo.toml"
        binary = "deephatch-sample-import"
        notes = b"DeepHatch native demo smoke: archive verified\n"
        login = b"DeepHatch native demo smoke: login verified\n"
        marker = notes + login
        passed = b"DeepHatch native demo smoke: PASS\n"
        with tempfile.TemporaryDirectory() as root, patch.object(smoke.subprocess, "run") as run:
            path = smoke.Path(root).resolve() / binary
            path.touch()
            artifact = {"reason": "compiler-artifact", "target": {"kind": ["bin"], "name": binary},
                        "manifest_path": str(manifest), "features": ["sample-import", "sample-import-smoke"],
                        "executable": str(path)}
            shell = Mock(pid=10)
            build = Mock(stdout=json.dumps(artifact))
            run.side_effect = [build, Mock(returncode=0, stdout=marker + passed)]
            smoke.archive_probe(shell, "46")
            close.assert_called_once_with(shell, "46")
            build_call, probe_call = run.call_args_list
            self.assertEqual(build_call.args[0], [
                "cargo", "build", "--manifest-path", str(manifest), "--locked", "--offline",
                "--features", "sample-import-smoke", "--bin", binary, "--message-format=json-render-diagnostics",
            ])
            self.assertTrue(build_call.kwargs["check"])
            self.assertEqual(probe_call.args[0], [path])
            self.assertEqual(probe_call.kwargs["timeout"], 30)
            for code, stdout in [(0, b""), (0, passed), (0, notes + passed), (0, login + passed), (0, marker), (0, marker + passed * 2),
                                 (1, marker + passed), (0, b"FAIL\n" + marker + passed)]:
                run.side_effect = [build, Mock(returncode=code, stdout=stdout)]
                with self.assertRaisesRegex(SystemExit, "evidence"):
                    smoke.archive_probe(shell, "46")
            run.side_effect = [build, Mock(returncode=1,
                                          stdout=b"canary\nDeepHatch native demo smoke: FAIL (document focus)\n")]
            with self.assertRaisesRegex(SystemExit, "document focus") as caught:
                smoke.archive_probe(shell, "46")
            self.assertNotIn("canary", str(caught.exception))
            run.side_effect = [build, smoke.subprocess.TimeoutExpired(binary, 30)]
            with self.assertRaises(smoke.subprocess.TimeoutExpired):
                smoke.archive_probe(shell, "46")
            run.side_effect = [Mock(stdout=json.dumps(dict(artifact, features=["sample-import"])))]
            with self.assertRaisesRegex(SystemExit, "Cargo did not report"):
                smoke.archive_probe(shell, "46")

    @patch.object(smoke, "shell_version", return_value="46")
    @patch.object(smoke, "query")
    @patch("builtins.print")
    def test_archive_overview_is_closed_only_on_verified_private_shell(self, output, query, version):
        shell = Mock(pid=10)
        shell.poll.return_value = None
        query.side_effect = ["(':1.42',)", "(uint32 10,)", "(<true>,)", "()", "(<false>,)"]
        smoke.close_overview(shell, "46")
        calls = [call.args for call in query.call_args_list]
        self.assertEqual(calls[3], ("gdbus", "call", "--session", "--dest", ":1.42",
                                    "--object-path", "/org/gnome/Shell", "--method",
                                    "org.freedesktop.DBus.Properties.Set", "org.gnome.Shell",
                                    "OverviewActive", "<false>"))
        self.assertEqual(calls[4], calls[2])
        self.assertIn(":1.42", calls[4])
        query.reset_mock()
        query.side_effect = ["(':1.42',)", "(uint32 10,)", "(<false>,)"]
        smoke.close_overview(shell, "46")
        self.assertEqual(query.call_count, 3)
        query.side_effect = ["(':1.42',)", "(uint32 10,)", "(<true>,)", "()"]
        with patch.object(smoke.time, "monotonic", side_effect=[0, 6]):
            with self.assertRaisesRegex(SystemExit, "did not close"):
                smoke.close_overview(shell, "46")
        for replies in [
            ["(':1.42',)", "(uint32 11,)"],
            ["(':1.42',)", "(uint32 10,)", ""],
            ["(':1.42',)", "(uint32 10,)", "(<true>,)", ""],
        ]:
            query.side_effect = replies
            with self.assertRaises(SystemExit):
                smoke.close_overview(shell, "46")
        version.return_value = None
        query.reset_mock()
        with self.assertRaises(SystemExit):
            smoke.close_overview(shell, "46")
        query.assert_not_called()

    def test_failure_only_reports_known_stage_names(self):
        for stage in ("document focus", "unexpected lock", "import", "native focus loss", "timeout"):
            output = f"DeepHatch native demo smoke: FAIL ({stage})\n".encode()
            self.assertEqual(smoke.archive_failure(output), stage)
        for output in [b"DeepHatch native demo smoke: FAIL (sensitive canary)\n",
                       b"DeepHatch native demo smoke: PASS\n", b"unknown\xff"]:
            self.assertEqual(smoke.archive_failure(output), "unrecognized result")
