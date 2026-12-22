"""Offline contract for the Bitwarden Cloud qualification matrix."""

import json
from datetime import date
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
PLAN = "docs/bitwarden-cloud-qualification.md"
MATRIX = "docs/bitwarden-cloud-matrix.json"
CASES = {
    "password-pbkdf2": "cloud",
    "password-argon2id": "cloud",
    "wrong-password": "cloud",
    "two-step-login": "cloud",
    "api-key-login": "cloud",
    "personal-note-read": "cloud",
    "lock-and-suspend": "cloud",
    "origin-and-tls-rejection": "offline",
    "invalid-prelogin-rejection": "offline",
    "interrupted-auth-and-sync": "offline",
    "item-write-round-trip": "cloud",
    "incremental-sync": "cloud",
    "organization-permissions": "cloud",
    "attachments": "cloud",
    "notifications": "cloud",
}


class BitwardenCloudQualificationTests(unittest.TestCase):
    def test_readme_links_to_plan_and_plan_links_to_matrix(self):
        self.assertIn(f"]({PLAN})", (ROOT / "README.md").read_text(encoding="utf-8"))
        self.assertIn(
            f"]({Path(MATRIX).name})", (ROOT / PLAN).read_text(encoding="utf-8")
        )

    def test_matrix_is_versioned_and_keeps_cloud_cases_separate(self):
        matrix = json.loads((ROOT / MATRIX).read_text(encoding="utf-8"))
        self.assertEqual(
            set(matrix), {"schema_version", "target", "regions", "cases", "results"}
        )
        self.assertEqual(matrix["schema_version"], 1)
        self.assertEqual(matrix["target"], "bitwarden-cloud")
        self.assertEqual(matrix["regions"], ["us", "eu"])
        self.assertEqual(matrix["cases"], CASES)
        self.assertIsInstance(matrix["results"], list)
        for result in matrix["results"]:
            with self.subTest(case=result.get("case")):
                self.assertEqual(
                    set(result),
                    {
                        "case", "region", "observed_utc", "service_build",
                        "deephatch_commit", "sdk_commit", "platform", "outcome",
                        "evidence_issue",
                    },
                )
                case = result["case"]
                self.assertIn(case, CASES)
                if CASES[case] == "cloud":
                    self.assertIn(result["region"], matrix["regions"])
                    self.assertTrue(result["service_build"].strip())
                else:
                    self.assertIsNone(result["region"])
                    self.assertIsNone(result["service_build"])
                self.assertEqual(
                    date.fromisoformat(result["observed_utc"]).isoformat(),
                    result["observed_utc"],
                )
                for revision in ("deephatch_commit", "sdk_commit"):
                    self.assertRegex(result[revision], r"\A[0-9a-f]{40}\Z")
                self.assertTrue(result["platform"].strip())
                self.assertIn(result["outcome"], {"passed", "failed", "blocked"})
                self.assertRegex(
                    result["evidence_issue"],
                    r"\Ahttps://github\.com/deephatch/deephatch/issues/[1-9][0-9]*(?:#issuecomment-[1-9][0-9]*)?\Z",
                )
