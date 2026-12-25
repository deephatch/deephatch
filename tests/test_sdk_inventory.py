"""Review the checked-in evidence without builds, network or Cargo caches."""

import json
import unittest
from unittest.mock import patch

from dev import sdk_inventory as inv


class InventoryTests(unittest.TestCase):
    def test_evidence_matches_lockfiles_and_selections(self):
        text = inv.OUTPUT.read_text(encoding="utf-8")
        data = json.loads(text)
        self.assertEqual(inv.render(data), text)
        self.assertEqual(data["sources"], inv.SOURCES)
        self.assertEqual(data["local_manifests"], inv.LOCAL)
        self.assertEqual(data["targets"], inv.TARGETS)
        expected = {p + "-" + t for p in inv.PROFILES for t in inv.TARGETS}
        self.assertEqual(set(data["graphs"]), expected)
        for profile, (root, feature) in inv.PROFILES.items():
            manifest = inv.LOCAL[root]
            self.assertEqual(data["profiles"][profile], {
                "manifest": manifest,
                "feature": feature or None,
                "lock_lf_sha256": inv.lock_digest(manifest),
            })
        counts = dict.fromkeys(expected, 0)
        sdk = dict.fromkeys(expected, 0)
        for key, row in data["packages"].items():
            self.assertIn(row["source"], ("registry", "local", "sdk"))
            self.assertEqual(key.startswith("bitwarden-"), row["source"] == "sdk")
            if row["source"] == "sdk":
                self.assertEqual(row["license"], "GPL-3.0-only OR LicenseRef-Bitwarden-SDK")
            selected = [g for group in row["selections"] for g in group["graphs"]]
            self.assertTrue(selected)
            self.assertEqual(len(selected), len(set(selected)))
            for graph in selected:
                counts[graph] += 1
                sdk[graph] += int(row["source"] == "sdk")
        for name in expected:
            self.assertEqual(counts[name], data["graphs"][name]["packages"])
            self.assertEqual(sdk[name], data["graphs"][name]["sdk_packages"])
            self.assertEqual(sdk[name], 0 if name.startswith("default-") else 23)

    def test_metadata_tracks_fork_time_dependencies_without_activating_compatibility(self):
        data = json.loads(inv.OUTPUT.read_text(encoding="utf-8"))
        for name, graph in data["graphs"].items():
            paths = graph["review_paths"]
            self.assertTrue(paths["chrono@0.4.45"][-2].startswith("serde_with@"))
            if name.startswith("default-"):
                self.assertNotIn("jiff@0.2.38", paths)
            else:
                self.assertTrue(paths["jiff@0.2.38"][-2].startswith("bitwarden-core@"))
        for package, forbidden in (("bitwarden-core@4.0.0", "chrono-compat"), ("schemars@1.2.3", "chrono04")):
            for selection in data["packages"][package]["selections"]:
                self.assertNotIn(forbidden, selection["features"])

    def test_metadata_is_locked_offline_and_target_specific(self):
        with patch.object(inv.subprocess, "run") as run:
            run.return_value.stdout = b"{}"
            inv.metadata("Cargo.toml", "native-live", "example-target")
        self.assertEqual(run.call_args.args[0], [
            "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
            "--manifest-path", "Cargo.toml", "--filter-platform", "example-target",
            "--features", "native-live",
        ])
        self.assertTrue(run.call_args.kwargs["capture_output"])

    @staticmethod
    def sample():
        root = "path+file:///sensitive/root"
        dep = "registry+sensitive/id"
        return {
            "version": 1,
            "packages": [
                {"id": root, "name": "deephatch-desktop", "version": "0.0.0", "source": None,
                 "manifest_path": str(inv.ROOT / inv.LOCAL["deephatch-desktop"]),
                 "license": "GPL-3.0-only", "license_file": None},
                {"id": dep, "name": "example", "version": "1.0.0",
                 "source": inv.SOURCES["registry"], "manifest_path": "/sensitive/path",
                 "license": None, "license_file": "/sensitive/notice"},
            ],
            "resolve": {
                "root": root,
                "nodes": [
                    {"id": root, "features": ["default"], "deps": [
                        {"pkg": dep, "dep_kinds": [{"kind": "build"}]},
                    ]},
                    {"id": dep, "features": ["b", "a"], "deps": []},
                ],
            },
        }

    def test_stable_order_no_paths_or_ids_and_edge_changes_are_visible(self):
        sample = self.sample()
        first = inv.project(sample, "deephatch-desktop", "")
        self.assertNotIn("sensitive", json.dumps(first))
        self.assertIsNone(first[0]["example@1.0.0"]["license"])
        self.assertTrue(first[0]["example@1.0.0"]["license_file"])
        sample["packages"].reverse()
        sample["resolve"]["nodes"].reverse()
        sample["resolve"]["nodes"][0]["features"].reverse()
        self.assertEqual(first, inv.project(sample, "deephatch-desktop", ""))
        sample["resolve"]["nodes"][1]["deps"][0]["dep_kinds"][0]["kind"] = None
        self.assertNotEqual(first, inv.project(sample, "deephatch-desktop", ""))

    def test_drift_rejected_before_publication(self):
        for field, invalid in (
            ("license", "/sensitive/path"), ("name", "bitwarden-core"),
            ("source", inv.SOURCES["sdk"][:-1]), ("source", "git+https://sensitive.invalid"),
        ):
            sample = self.sample()
            sample["packages"][1][field] = invalid
            with self.assertRaises(ValueError):
                inv.project(sample, "deephatch-desktop", "")
        sample = self.sample()
        sample["packages"][0]["manifest_path"] = str(inv.ROOT / "external/Cargo.toml")
        with self.assertRaises(ValueError):
            inv.project(sample, "deephatch-desktop", "")
        sample = self.sample()
        sample["resolve"]["nodes"][0]["deps"].clear()
        with self.assertRaises(ValueError):
            inv.project(sample, "deephatch-desktop", "")

    def test_review_paths_are_shortest_and_deterministic(self):
        edges = [("root", "z", "normal"), ("root", "a", "build"),
                 ("a", "chrono@1", "normal"), ("z", "chrono@1", "normal"),
                 ("z", "root", "normal")]
        self.assertEqual(inv.review_paths("root", reversed(edges)),
                         {"chrono@1": ["root", "a", "chrono@1"]})
        edges.append(("root", "chrono@1", "normal"))
        self.assertEqual(inv.review_paths("root", edges), {"chrono@1": ["root", "chrono@1"]})
