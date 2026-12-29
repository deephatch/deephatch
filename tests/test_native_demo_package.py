"""Keep the sample, local Vaultwarden, and smoke Mac bundles distinct."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from dev import package_native_demo as wrapper


class LocalVaultPackageTests(unittest.TestCase):
    def test_guarded_windows_request_content_protection_at_creation(self):
        root = Path(__file__).resolve().parents[1] / "src-tauri"
        for folder in ("native-demo", "native-live"):
            with self.subTest(folder=folder):
                path = root / folder / "tauri.conf.json"
                app = json.loads(path.read_text(encoding="utf-8"))["app"]
                window, = app["windows"]
                self.assertEqual(window["label"], "main")
                self.assertIs(window["create"], False)
                self.assertIs(window.get("contentProtected"), True)
                capability, = app["security"]["capabilities"]
                self.assertCountEqual(
                    capability["permissions"],
                    ["core:event:allow-listen", "core:event:allow-unlisten"],
                )

    def test_live_window_retains_the_offline_demo_restrictions(self):
        root = Path(__file__).resolve().parents[1] / "src-tauri"

        def config(folder):
            return json.loads((root / folder / "tauri.conf.json").read_text(encoding="utf-8"))

        live = config("native-live")
        demo = config("native-demo")
        self.assertEqual(live["identifier"], wrapper.LIVE_ID)
        self.assertNotEqual(live["identifier"], demo["identifier"])
        self.assertFalse(live["bundle"]["active"])
        self.assertEqual(live["build"], demo["build"])
        self.assertEqual(live["app"]["security"], demo["app"]["security"])
        self.assertEqual(len(live["app"]["windows"]), 1)
        window = live["app"]["windows"][0]
        self.assertFalse(window["devtools"])
        self.assertFalse(window["dragDropEnabled"])
        self.assertFalse(window["create"])
        self.assertTrue(window["incognito"])

    @unittest.skipUnless(os.name == "posix", "The macOS helper checks Unix executable permissions")
    @patch("platform.machine", return_value="arm64")
    def test_wrapper_rejects_smoke_and_mismatched_local_builds(self, _):
        for live in (True, False):
            with self.subTest(live=live), tempfile.TemporaryFile() as binary:
                os.fchmod(binary.fileno(), 0o700)
                binary.write(struct.pack("<IIII", 0xFEEDFACF, 0x0100000C, 0, 2))
                binary.write((wrapper.LIVE_ID if live else wrapper.BUNDLE_ID).encode("ascii"))
                binary.write(b"Native demo command denied demo_unlock")
                binary.flush()
                wrapper.validate_binary(binary, live=live)
                with self.assertRaises(ValueError):
                    wrapper.validate_binary(binary, live=not live)
                binary.write(b"local-smoke-request" if live else b"demo-smoke-focus-lost")
                binary.flush()
                with self.assertRaisesRegex(ValueError, "smoke"):
                    wrapper.validate_binary(binary, live=live)

class PackagingDiagnosticsTests(unittest.TestCase):
    CANARY = "synthetic-private-path"
    ARGS = ["package_native_demo.py", "--binary", CANARY, "--destination", CANARY + ".app"]

    def invoke(self, args, expected):
        output = StringIO()
        with patch.object(sys, "argv", args), redirect_stdout(output), redirect_stderr(output):
            if expected:
                with self.assertRaises(SystemExit) as error:
                    wrapper.main()
                self.assertEqual(error.exception.code, expected)
            else:
                wrapper.main()
        self.assertNotIn(self.CANARY, output.getvalue())
        return output.getvalue()

    def test_success_and_argument_errors_omit_paths(self):
        with patch.object(wrapper, "package", return_value=Path(self.CANARY)):
            self.assertIn("created", self.invoke(self.ARGS, 0))
        self.invoke(self.ARGS + ["--" + self.CANARY], 2)

    def test_failure_categories_never_echo_exceptions(self):
        for failure, hint in [
            (FileExistsError(self.CANARY), "already exists"),
            (OSError(self.CANARY), "permissions"),
            (ValueError(self.CANARY), "binary"),
            (RuntimeError(self.CANARY), "paths"),
            (Exception(self.CANARY), "Unexpected packaging failure"),
            (subprocess.CalledProcessError(1, [self.CANARY], stderr=self.CANARY), "signature"),
        ]:
            with self.subTest(failure=type(failure)), patch.object(wrapper, "package", side_effect=failure):
                self.assertIn(hint, self.invoke(self.ARGS, 1))

    def test_existing_valid_signature_is_verified_without_resigning(self):
        destination = Path(self.CANARY)
        with patch.object(wrapper.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as run:
            wrapper.ensure_local_signature(destination)
        run.assert_called_once_with([wrapper.CODESIGN, "--verify", "--strict", str(destination)], capture_output=True)

    @unittest.skipUnless(os.name == "posix", "macOS packaging needs Unix file semantics")
    def test_signature_checks_are_quiet_and_failures_clean_up(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(wrapper.sys, "platform", "darwin"), \
                patch.object(wrapper.platform, "machine", return_value="arm64"):
            root = Path(folder).resolve()
            binary = root / self.CANARY
            binary.write_bytes(struct.pack("<IIII", 0xFEEDFACF, 0x0100000C, 0, 2)
                               + wrapper.BUNDLE_ID.encode() + b" Native demo command denied demo_unlock")
            binary.chmod(0o700)
            for fail_at in (2, 3, None):
                destination = root / "target" / (self.CANARY + str(fail_at) + ".app")
                calls = []

                def sign(command, **kwargs):
                    calls.append(command)
                    self.assertIs(kwargs.get("capture_output"), True)
                    if len(calls) == fail_at:
                        self.assertIs(kwargs.get("check"), True)
                        raise subprocess.CalledProcessError(1, command, stderr=self.CANARY.encode())
                    return subprocess.CompletedProcess(command, int(len(calls) == 1),
                                                       stdout=self.CANARY.encode(), stderr=self.CANARY.encode())

                with self.subTest(fail_at=fail_at), patch.object(wrapper, "ROOT", root), \
                        patch.object(wrapper.subprocess, "run", side_effect=sign):
                    message = self.invoke(["package_native_demo.py", "--binary", str(binary),
                                           "--destination", str(destination)], 1 if fail_at else 0)
                    self.assertIn("signature" if fail_at else "created", message)
                    self.assertEqual(destination.exists(), fail_at is None)
                    verify = [wrapper.CODESIGN, "--verify", "--strict", str(destination)]
                    self.assertEqual(calls, [verify, [wrapper.CODESIGN, "--force", "--sign", "-",
                                                     "--timestamp=none", str(destination)], verify][:fail_at])


@unittest.skipUnless(os.name == "posix", "The candidate check uses Unix file flags")
class HomePathTests(unittest.TestCase):
    def test_read_only_literal_home_check_and_fixed_diagnostics(self):
        from dev import check_native_home as check

        canary = "private-synthetic-canary"
        home = Path("/example") / canary / "東京"
        with tempfile.TemporaryDirectory() as folder, patch.object(check.sys, "platform", "darwin"), \
                patch.object(check.Path, "home", return_value=home):
            candidate = Path(folder) / canary
            linked = candidate.with_suffix(".link")
            linked.symlink_to(candidate)
            for data, expected in [(b"", 2), (b"clean example", 0),
                                   (b"x" * 65534 + os.fsencode(home) + b"/example", 1)]:
                candidate.write_bytes(data)
                output = StringIO()
                with redirect_stdout(output), redirect_stderr(output):
                    self.assertEqual(check.main([candidate]), expected)
                    self.assertEqual(check.main([linked]), 2)
                self.assertNotIn(canary, output.getvalue())
                self.assertEqual(candidate.read_bytes(), data)
