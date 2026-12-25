"""The synthetic importer is an opt-in wrapper, separate from the live and default graphs."""

import tomllib
import unittest
from pathlib import Path


DESKTOP = Path(__file__).resolve().parents[1] / "src-tauri"
WRAPPER = DESKTOP / "sample-import"


def read(directory, filename):
    return tomllib.loads((directory / filename).read_text(encoding="utf-8"))


class SampleImportHostTests(unittest.TestCase):
    def test_default_and_live_do_not_resolve_the_importer(self):
        name = "deephatch-import-preview"
        for directory in (DESKTOP, DESKTOP / "native-live"):
            with self.subTest(directory=directory.name):
                self.assertNotIn(name, read(directory, "Cargo.toml")["dependencies"])
                self.assertNotIn(name, {pkg["name"] for pkg in read(directory, "Cargo.lock")["package"]})
        packages = {pkg["name"] for pkg in read(WRAPPER, "Cargo.lock")["package"]}
        self.assertIn(name, packages)
        self.assertIn("deephatch-desktop", packages)
        self.assertNotIn("deephatch-synthetic-client", packages)
        self.assertFalse(any(pkg.startswith("bitwarden-") for pkg in packages))

    def test_wrapper_requires_explicit_opt_in_and_is_unpublished(self):
        manifest = read(WRAPPER, "Cargo.toml")
        self.assertFalse(manifest["package"]["publish"])
        self.assertEqual(manifest["bin"][0]["required-features"], ["sample-import"])
        self.assertFalse(manifest["features"].get("default"))
        self.assertEqual(set(manifest["features"]["sample-import"]), {
            "dep:deephatch-desktop", "dep:deephatch-import-preview",
        })
        desktop = manifest["dependencies"]["deephatch-desktop"]
        self.assertEqual(desktop["features"], ["sample-import-host"])
        self.assertTrue(all(dep["optional"] for dep in manifest["dependencies"].values()))

    def test_both_samples_share_the_value_free_warning_adapter(self):
        otp = (DESKTOP / "sample-otp" / "main.rs").read_text(encoding="utf-8")
        self.assertIn('#[path = "../sample-import/backend.rs"]', otp)
        bridge = (WRAPPER / "backend.rs").read_text(encoding="utf-8")
        for name in ("Passkey", "Hotp", "Totp"):
            with self.subTest(name=name):
                self.assertIn(f'Omission::{name} => "{name.lower()}"', bridge)
        self.assertNotIn("otpauth://", bridge.lower())

    def test_only_separate_otp_wrapper_adds_the_vault_sdk(self):
        wrapper = DESKTOP / "sample-otp"
        manifest = read(wrapper, "Cargo.toml")
        self.assertFalse(manifest["package"]["publish"])
        self.assertEqual(manifest["bin"][0]["required-features"], ["sample-otp"])
        self.assertFalse(manifest["features"].get("default"))
        self.assertTrue(all(dep["optional"] for dep in manifest["dependencies"].values()))
        packages = {pkg["name"] for pkg in read(wrapper, "Cargo.lock")["package"]}
        self.assertTrue({"deephatch-import-preview", "deephatch-synthetic-totp",
                         "bitwarden-vault"}.issubset(packages))
        self.assertNotIn("deephatch-synthetic-client", packages)
        for directory in (DESKTOP, WRAPPER, DESKTOP / "native-live"):
            with self.subTest(directory=directory.name):
                names = {pkg["name"] for pkg in read(directory, "Cargo.lock")["package"]}
                self.assertNotIn("deephatch-synthetic-totp", names)
                self.assertNotIn("bitwarden-vault", names)
