"""Verify the reviewed wrapper against its upstream bytes offline, including on CRLF hosts."""

from hashlib import sha256
import json
from pathlib import Path
import tomllib
import unittest

from dev import hosted_sdk


ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor/nsworkspace-0.2.0"
PACKAGE = "deephatch-nsworkspace"
UPSTREAM = {
    "LICENSE": "fea1bfee3d8b6f156e71fdbf014f8bdfd6706065ac62d377c499b9c9230e02d7",
    "src/events.rs": "27de643b642335a21464ddf51d7ab1678d345bab7c3e42147293657be117556f",
    "src/lib.rs": "d7895c3892150e87b726975bd117909fc1add9b4a77ed511b3354dca0ce03ae5",
    "src/monitor.rs": "4d78158af7c61c9e79ee600bbe66ebdc79a154882bb9d6c3d89bc6984e1a0d55",
    "src/parse.rs": "b07fcc419e7a4d44b8700ba12736126b232ff0cf6a47359774f29b2c8aae6de0",
}


def manifest(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


class WorkspaceTests(unittest.TestCase):
    def test_only_reviewed_queue_and_warning_edits(self):
        self.assertEqual({p.relative_to(VENDOR).as_posix() for p in VENDOR.rglob("*.rs")},
                         {path for path in UPSTREAM if path.endswith(".rs")})
        for path, checksum in UPSTREAM.items():
            data = (VENDOR / path).read_bytes().replace(b"\r\n", b"\n")
            if path == "src/monitor.rs":
                for local, original in (
                    (b"dispatch2::DispatchQueue::main().exec_async", b"dispatch::Queue::main().exec_async"),
                    (b"use objc2_foundation::{NSNotification, NSObject, NSObjectProtocol, NSString};",
                     b"use objc2_foundation::{\n"
                     b"    NSNotification, NSObject, NSObjectNSThreadPerformAdditions, NSObjectProtocol,\n"
                     b"    NSString,\n};"),
                    (b"use crate::parse::{", b"use crate::monitor;\nuse crate::parse::{"),
                    (b"app.terminate(None);", b"unsafe { app.terminate(None) };"),
                ):
                    self.assertEqual(data.count(local), 1)
                    data = data.replace(local, original)
            self.assertEqual(sha256(data).hexdigest(), checksum, path)

    def test_optional_mac_dependency_and_locked_sources(self):
        app = manifest(ROOT / "src-tauri/Cargo.toml")
        dep = app["target"]['cfg(target_os = "macos")']["dependencies"]["nsworkspace"]
        self.assertEqual(dep["package"], PACKAGE)
        self.assertTrue(dep["optional"])
        self.assertEqual((ROOT / "src-tauri" / dep["path"]).resolve(), VENDOR)
        upstream = (VENDOR / "Cargo.toml").read_bytes().replace(b"\r\n", b"\n")
        upstream = upstream.replace(b'name = "deephatch-nsworkspace"\npublish = false', b'name = "nsworkspace"')
        upstream = upstream.replace(b'dispatch2 = "=0.3.1"', b'dispatch = "0.2"')
        upstream = upstream.replace(b'[lints.rust]', b'[dev-dependencies]\nctrlc = "3.2.5"\n\n[lints.rust]')
        self.assertEqual(sha256(upstream).hexdigest(),
                         "32a7071315dce8f7071e2f51d12ac93a4a33575345f2ebd4e3faeba3b2c9fb8c")
        vendor = manifest(VENDOR / "Cargo.toml")
        self.assertFalse(vendor["package"]["publish"])
        self.assertEqual(vendor["package"]["license"], "MIT")
        self.assertEqual(vendor["dependencies"]["dispatch2"], "=0.3.1")
        self.assertNotIn("dispatch", vendor["dependencies"])
        for directory in ("", "native-live", "sample-import", "sample-otp"):
            rows = manifest(ROOT / "src-tauri" / directory / "Cargo.lock")["package"]
            self.assertFalse({"dispatch", "nsworkspace"} & {row["name"] for row in rows})
            wrapper, = [row for row in rows if row["name"] == PACKAGE]
            self.assertNotIn("source", wrapper)
            self.assertIn("dispatch2", wrapper["dependencies"])

    def test_inventory_and_preflight(self):
        hosted_sdk.preflight()
        packages = json.loads((ROOT / "docs/sdk-inventory.json").read_text())["packages"]
        self.assertFalse(any(key.startswith(("dispatch@", "nsworkspace@")) for key in packages))
        row = packages[PACKAGE + "@0.2.0"]
        self.assertEqual(row["source"], "local")
        self.assertEqual(row["selections"], [{"features": [], "graphs": ["live-mac", "quick-mac"]}])
        with self.assertRaises(ValueError):
            hosted_sdk.verify_tree("bitwarden-core v1\nbitwarden-crypto v1\np521 v0.14.1\ndispatch v0.2.0")
