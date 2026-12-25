"""Repository checks for the desktop preview's deny-by-default policy."""

from html.parser import HTMLParser
import json
import os
from pathlib import Path
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]
HOST = ROOT / "src-tauri"


class PreviewHtml(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags = []

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))


class DesktopContractTests(unittest.TestCase):
    def config(self):
        path = HOST / "tauri.conf.json"
        self.assertTrue(path.is_file(), "Tauri host configuration is missing")
        return json.loads(path.read_text(encoding="utf-8"))

    def test_host_uses_packaged_assets_and_one_guarded_window(self):
        config = self.config()
        self.assertEqual(config["build"]["frontendDist"], "../dist")
        self.assertNotIn("devUrl", config["build"])
        app = config["app"]
        self.assertFalse(app["withGlobalTauri"])
        self.assertEqual(len(app["windows"]), 1)
        main = app["windows"][0]
        self.assertEqual((main["label"], main["url"]), ("main", "index.html"))
        self.assertFalse(main["create"], "Rust must attach navigation guards before creating the window")
        self.assertFalse(main["devtools"])

    def test_desktop_preview_has_no_installer_or_updater(self):
        config = self.config()
        self.assertIs(config["bundle"]["active"], False)
        self.assertIs(config["bundle"].get("createUpdaterArtifacts", False), False)
        self.assertNotIn("updater", config.get("plugins", {}))

        lock = (HOST / "Cargo.lock").read_text(encoding="utf-8")
        self.assertNotRegex(lock, r'(?m)^name = "tauri-plugin-updater"$')

    def test_deny_by_default_csp_and_no_capabilities(self):
        security = self.config()["app"]["security"]
        directives = dict(d.strip().split(maxsplit=1) for d in security["csp"].split(";") if d.strip())
        for directive in ("default-src", "connect-src", "frame-src", "object-src", "base-uri", "form-action"):
            self.assertEqual(directives[directive], "'none'", directive)
        self.assertEqual(directives["script-src"], "'self'")
        self.assertEqual(directives["style-src"], "'self'")
        self.assertEqual(security["capabilities"], [])
        self.assertFalse(security["assetProtocol"]["enable"])
        self.assertFalse(any((HOST / "capabilities").glob("*")))

    def test_locked_document_contains_no_credential_or_network_surfaces(self):
        file = ROOT / "ui" / "index.html"
        self.assertTrue(file.is_file(), "packaged preview HTML source is missing")
        html = file.read_text(encoding="utf-8")
        parser = PreviewHtml()
        parser.feed(html)
        self.assertIn(("main", {"id": "locked-preview"}), parser.tags)
        self.assertIn("Vault locked", html)
        self.assertIn("No vault is connected", html)
        self.assertFalse({tag for tag, _ in parser.tags} & {"form", "input", "textarea", "iframe", "a"})
        self.assertEqual([attrs for tag, attrs in parser.tags if tag == "script"], [{"type": "module", "src": "./main.js"}])
        self.assertEqual([attrs for tag, attrs in parser.tags if tag == "link"], [{"rel": "stylesheet", "href": "./shell.css"}])

    def test_every_shell_allows_only_local_packaged_artwork(self):
        for folder in (HOST, HOST / "native-demo", HOST / "native-live"):
            with self.subTest(config=folder.name):
                config = json.loads((folder / "tauri.conf.json").read_text(encoding="utf-8"))
                csp = config["app"]["security"]["csp"]
                self.assertEqual([d.split() for d in csp.split(";") if d.strip().startswith("img-src")],
                                 [["img-src", "'self'"]])
                self.assertIn("default-src 'none'", csp)
                self.assertIn("object-src 'none'", csp)

    def test_locked_brand_is_decorative_and_has_no_actions(self):
        parser = PreviewHtml()
        parser.feed((ROOT / "ui/index.html").read_text(encoding="utf-8"))
        self.assertFalse(any(tag == "button" or "tabindex" in attrs for tag, attrs in parser.tags))
        icons = [attrs for tag, attrs in parser.tags if tag == "img"]
        self.assertEqual(len(icons), 2)
        for icon in icons:
            self.assertEqual(icon["src"], "./deephatch-icon.png")
            self.assertEqual(icon["alt"], "")
        self.assertIn("./coast.webp", (ROOT / "ui/shell.css").read_text(encoding="utf-8"))
        assets = ROOT / "dev/native-demo"
        self.assertEqual((assets / "deephatch-icon.png").read_bytes()[:8], b"\x89PNG\r\n\x1a\n")
        self.assertEqual((assets / "coast.webp").read_bytes()[8:12], b"WEBP")

    def test_desktop_lockfile_excludes_sdk_and_fixture_packages(self):
        lock = (HOST / "Cargo.lock").read_text(encoding="utf-8")
        self.assertNotRegex(lock, r'(?m)^name = "(?:bitwarden-|deephatch-(?:sdk-|fixture-|prelogin|import-))')

    def test_desktop_defaults_to_only_the_packaged_protocol(self):
        manifest = (HOST / "Cargo.toml").read_text(encoding="utf-8")
        self.assertRegex(manifest, r'(?m)^default\s*=\s*\[\s*"custom-protocol"\s*\]\s*$')

    def test_repository_ignores_finder_metadata_at_any_depth(self):
        for path in (".DS_Store", "src-tauri/tests/.DS_Store"):
            with self.subTest(path=path):
                result = subprocess.run(
                    ["git", "-c", f"core.excludesFile={os.devnull}",
                     "check-ignore", "-v", "--no-index", "--", path],
                    cwd=ROOT,
                    text=True,
                    capture_output=True,
                )
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertRegex(result.stdout, r"^\.gitignore:\d+:\.DS_Store\t")


if __name__ == "__main__":
    unittest.main()
