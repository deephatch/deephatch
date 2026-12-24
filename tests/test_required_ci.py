"""Guard all six main ruleset contexts using only the standard library."""

from pathlib import Path
import unittest


WORKFLOWS = Path(__file__).resolve().parents[1] / ".github" / "workflows"
REQUIRED = {
    "verify.yml": ("foundation", "Foundation"),
    "desktop-preview.yml": ("desktop", "Desktop build"),
}


class RequiredCiTests(unittest.TestCase):
    def test_main_and_all_pr_bases_without_duplicate_feature_push_runs(self):
        for filename in REQUIRED:
            with self.subTest(workflow=filename):
                workflow = (WORKFLOWS / filename).read_text(encoding="utf-8")
                triggers = workflow.split("\non:\n", 1)[1].split("\npermissions:", 1)[0]
                self.assertEqual(triggers.strip().splitlines(), [
                    "push:",
                    "    branches: [main]",
                    "  pull_request:",
                    "    types: [opened, synchronize, reopened, edited]",
                ])

    def test_required_contexts_run_unconditionally(self):
        for filename, (job, label) in REQUIRED.items():
            with self.subTest(workflow=filename):
                workflow = (WORKFLOWS / filename).read_text(encoding="utf-8")
                header = workflow.split("    steps:", 1)[0]
                self.assertIn("permissions:\n  contents: read\n", header)
                self.assertIn("jobs:\n  " + job + ":\n    name: " + label + " (${{ matrix.os }})\n", header)
                self.assertIn("    runs-on: ${{ matrix.os }}\n", header)
                self.assertIn("        os: [ubuntu-24.04, macos-15, windows-2025]\n", header)
                self.assertNotRegex(header, r"(?m)^\s*(if|exclude|continue-on-error|concurrency):")
