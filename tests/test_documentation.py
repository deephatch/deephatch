"""Repository contract for the architecture source and README entry point."""

import hashlib
from pathlib import Path
import re
import subprocess
import unittest
from urllib.parse import unquote, urlsplit


ROOT = Path(__file__).resolve().parents[1]
ARCHITECTURE = "docs/deephatch_cross_platform_desktop_client_architecture.md"
# Update only when a replacement source-of-truth document is approved.
ARCHITECTURE_SHA256 = "236ba287add3d794a7675a280562cc4fff6f6a18fd9b2d691d50fe3983cf26d0"


class DocumentationTests(unittest.TestCase):
    def test_openspec_workflow_is_discoverable(self):
        agents = (ROOT / "AGENTS.md").read_text(encoding="utf-8")
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        for path in ("openspec/specs/", "openspec/changes/"):
            with self.subTest(path=path):
                self.assertIn(path, agents)
                self.assertTrue((ROOT / path).is_dir())
        self.assertIn("https://openspec.dev/", agents)
        self.assertIn("openspec validate --all --strict", agents)
        self.assertIn("openspec validate --all --strict", readme)
        self.assertIn("openspec/specs/native-vault-lifecycle/spec.md", readme)

    def test_architecture_matches_supplied_bytes(self):
        self.assertTrue((ROOT / ARCHITECTURE).is_file(), "architecture file is missing")
        self.assertEqual(
            hashlib.sha256((ROOT / ARCHITECTURE).read_bytes()).hexdigest(),
            ARCHITECTURE_SHA256,
        )

    def test_git_does_not_convert_architecture_line_endings(self):
        attr = subprocess.run(
            ["git", "check-attr", "text", "--", ARCHITECTURE],
            cwd=ROOT,
            check=True,
            text=True,
            capture_output=True,
        ).stdout.strip()
        self.assertEqual(attr, f"{ARCHITECTURE}: text: unset")

    def test_readme_links_to_architecture_and_packaging_and_local_links_resolve(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        relative_links = []
        for target in re.findall(r"\[[^\]\n]+\]\(([^\s)]+)\)", readme):
            url = urlsplit(target)
            if not url.scheme and not url.netloc and url.path:
                with self.subTest(target=target):
                    path = (ROOT / unquote(url.path)).resolve()
                    self.assertTrue(path.is_relative_to(ROOT), "link escapes the repo")
                    self.assertTrue(path.exists(), "link target does not exist")
                relative_links.append(url.path)
        self.assertIn(ARCHITECTURE, relative_links)
        self.assertIn("docs/desktop-packaging.md", relative_links)

    def test_readme_links_to_root_known_issues(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIn("KNOWN_ISSUES.md", re.findall(r"\[[^\]\n]+\]\(([^\s)]+)\)", readme))

    def test_import_preview_is_isolated_and_has_a_reproducible_command(self):
        manifest = "crates/import-preview/Cargo.toml"
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIn(f"cargo test --manifest-path {manifest} --locked --offline", readme)
        self.assertIn("https://github.com/deephatch/deephatch/issues/7", readme)
        self.assertTrue((ROOT / manifest).with_name("Cargo.lock").is_file())
        for path in ("Cargo.toml", "Cargo.lock", "src-tauri/Cargo.toml", "src-tauri/Cargo.lock", "package.json"):
            with self.subTest(path=path):
                self.assertNotIn("import-preview", (ROOT / path).read_text(encoding="utf-8"))
        workflow = (ROOT / ".github/workflows/verify.yml").read_text(encoding="utf-8")
        self.assertIn(f"cargo +1.89.0 test --manifest-path {manifest} --locked --offline", workflow)

    def test_known_issues_links_to_sdk_qualification_tracker(self):
        known_issues = ROOT / "KNOWN_ISSUES.md"
        self.assertTrue(known_issues.is_file(), "root known-issues file is missing")
        self.assertIn(
            "https://github.com/deephatch/deephatch/issues/4",
            re.findall(r"\[[^\]\n]+\]\(([^\s)]+)\)", known_issues.read_text(encoding="utf-8")),
        )


if __name__ == "__main__":
    unittest.main()
