"""The synthetic importer is an opt-in wrapper, separate from the live and default graphs."""

import tomllib
import unittest
from pathlib import Path


DESKTOP = Path(__file__).resolve().parents[1] / "src-tauri"
WRAPPER = DESKTOP / "sample-import"


def read(directory, filename):
    return tomllib.loads((directory / filename).read_text(encoding="utf-8"))


class SampleImportHostTests(unittest.TestCase):
    def test_only_private_wrapper_resolves_the_importer(self):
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
