"""Offline synthetic checks. No private notice packet or Cargo cache is required."""

from contextlib import redirect_stdout
from io import StringIO
import json
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from dev import sdk_notices as notices
from dev.sdk_inventory import digest


class NoticeTests(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        (self.root / "documents").mkdir()
        data = b"private candidate"
        name = "documents/" + digest(data) + ".txt"
        self.document = self.root / name
        self.document.write_bytes(data)
        evidence = {"copy": name, "sha256": digest(data), "bytes": len(data)}
        self.records = {
            "example@1": {"source": "registry", "license": "MIT"},
            "other@2": {"source": "registry", "license": "MPL-2.0"},
            "optional@3": {"source": "registry", "license": "MIT"},
        }
        self.active = ["example@1", "other@2"]
        self.index = {
            "profiles": ["quick-mac"], "target": notices.TARGET, "sdk": notices.inv.PIN,
            "inventory_sha256": digest(b"inventory"), "lock_sha256": digest(b"lock"),
            "active_sha256": digest(b"example@1\nother@2\n"), "distinct_documents": 1,
            "counts": {"Packaged": 1, "Gap": 1},
            "packages": {
                "example@1": {"source": "registry", "declaration": "MIT", "status": "Packaged",
                              "archive_sha256": "foo", "documents": [evidence]},
                "other@2": {"source": "registry", "declaration": "MPL-2.0", "status": "Gap",
                            "archive_sha256": "bar", "documents": [], "embedded_header": evidence},
            },
        }
        graph = {"active": self.active, "metadata_only": ["optional@3"], "target": notices.TARGET,
                 "feature": notices.FEATURE, "active_sha256": self.index["active_sha256"],
                 "metadata_graph_sha256": "graph"}
        (self.root / "active.json").write_text(json.dumps(graph))
        self.pin()
        self.enterContext(patch.object(notices, "projection", return_value=(
            self.records, "graph", self.active, {"example@1": "foo", "other@2": "bar"},
            digest(b"inventory"), digest(b"lock"))))

    def pin(self):
        raw = json.dumps(self.index).encode()
        (self.root / "index.json").write_bytes(raw)
        self.enterContext(patch.object(notices, "INDEX_SHA256", digest(raw)))

    def run_check(self, expected):
        out = StringIO()
        with redirect_stdout(out):
            self.assertEqual(notices.main([str(self.root)]), expected)
        self.assertNotIn(str(self.root), out.getvalue())
        self.assertNotIn("private", out.getvalue())
        return out.getvalue()

    def test_match_reports_gap_and_distinct_files(self):
        output = self.run_check(0)
        self.assertIn("2 active", output)
        self.assertIn("1 distinct", output)
        self.assertIn("Gap=1", output)

    def test_drift_and_missing_documents_fail_closed(self):
        self.document.write_bytes(b"changed candidate")
        self.run_check(1)
        self.document.unlink()
        self.run_check(1)

    @unittest.skipIf(sys.platform == "win32", "Symlink privilege is optional on Windows")
    def test_document_link_is_rejected_even_for_matching_bytes(self):
        target = self.document.rename(self.root / "outside")
        self.document.symlink_to(target)
        self.run_check(1)

    def test_input_pins_and_graph_evidence_must_match(self):
        for field in ["inventory_sha256", "lock_sha256", "sdk", "target"]:
            with self.subTest(field=field), patch.dict(self.index, {field: "changed"}):
                self.pin()
                self.run_check(1)
        self.pin()
        (self.root / "active.json").write_text("{}")
        self.run_check(1)

    def test_index_cannot_redefine_its_own_evidence(self):
        self.index["packages"]["example@1"]["status"] = "private data"
        (self.root / "index.json").write_text(json.dumps(self.index))
        self.run_check(1)

    def test_stale_projection_or_package_set_fails(self):
        self.active.pop()
        self.run_check(1)
        self.active.append("other@2")
        self.index["packages"].pop("other@2")
        self.pin()
        self.run_check(1)

    def test_archive_declaration_or_source_mismatch_fails(self):
        row = self.index["packages"]["example@1"]
        for key in ["archive_sha256", "declaration", "source"]:
            with self.subTest(key=key), patch.dict(row, {key: "changed"}):
                self.pin()
                self.run_check(1)

    def test_tree_only_includes_normal_and_build_dependencies(self):
        with patch.object(notices.subprocess, "run") as run:
            run.return_value.stdout = "example v1 (/example/path)\nexample v1 (*)\nother v2\n"
            self.assertEqual(notices.active_packages(), self.active)
            command = run.call_args.args[0]
            self.assertIn("--locked", command)
            self.assertIn("--offline", command)
            self.assertIn("normal,build", command)
            self.assertIn("mac-quick-access", command)
            self.assertIn("aarch64-apple-darwin", command)
            run.return_value.stdout = "unknown input"
            with self.assertRaises(ValueError):
                notices.active_packages()
