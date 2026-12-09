"""Keep the repository license, package declaration, and README aligned."""

import hashlib
from pathlib import Path
import re
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]
SPDX = "GPL-3.0-only"
# Verbatim plain text from https://www.gnu.org/licenses/gpl-3.0.txt.
GPL_V3_SHA256 = "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986"


class LicensingTests(unittest.TestCase):
    def test_license_is_the_verbatim_gnu_gpl_v3(self):
        license_bytes = (ROOT / "LICENSE").read_bytes()
        self.assertEqual(hashlib.sha256(license_bytes).hexdigest(), GPL_V3_SHA256)

    def test_license_keeps_lf_even_when_git_defaults_to_crlf(self):
        attr = subprocess.run(
            ["git", "-c", "core.autocrlf=true", "check-attr", "eol", "--", "LICENSE"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        self.assertEqual(attr, "LICENSE: eol: lf")

    def test_cargo_package_uses_gpl_v3_only(self):
        manifest = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
        package = re.search(r"^\[package\]\s*$([^\[]*)", manifest, re.MULTILINE)
        if package is None:
            self.fail("Cargo manifest has no package section")
        self.assertRegex(package.group(1), rf'(?m)^license\s*=\s*"{re.escape(SPDX)}"\s*$')

    def test_readme_links_the_declared_license(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIn(f"[{SPDX}](LICENSE)", readme)


if __name__ == "__main__":
    unittest.main()
