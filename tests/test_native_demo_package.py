"""Keep the sample, local Vaultwarden, and smoke Mac bundles distinct."""

import json
import os
from pathlib import Path
import struct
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
