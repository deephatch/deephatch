"""Repository checks for the desktop preview's deny-by-default policy."""

from html.parser import HTMLParser
import json
from pathlib import Path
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
        self.assertFalse({tag for tag, _ in parser.tags} & {"form", "input", "textarea", "iframe", "a"})
        self.assertEqual([attrs for tag, attrs in parser.tags if tag == "script"], [{"type": "module", "src": "./main.js"}])
        self.assertEqual([attrs for tag, attrs in parser.tags if tag == "link"], [{"rel": "stylesheet", "href": "./shell.css"}])


if __name__ == "__main__":
    unittest.main()
