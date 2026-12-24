"""Offline contract for the disposable multi-item vault dataset."""

import contextlib
import io
import json
from pathlib import Path
import tempfile
import traceback
import unittest
from unittest.mock import patch

from dev.vaultwarden import synthetic_dataset


class SyntheticVaultDatasetTests(unittest.TestCase):
    def test_populated_demo_details_are_separate_from_live_data(self):
        demo = synthetic_dataset.load_demo_details()
        live = synthetic_dataset.load_dataset()
        self.assertEqual(demo["card"]["number"], "0000000000000000")
        self.assertEqual(demo["identity"]["email"], "alex@example.invalid")
        for kind in demo:
            self.assertEqual(set(live["synthetic-" + kind]), {"id", "kind", "title"})

    def test_invalid_demo_values_are_rejected_with_fixed_diagnostics(self):
        for name, value in [("email", "marker"), ("number", "é" * 257),
                            ("number", "marker\n"), ("number", 0), ("number", "")]:
            demo = synthetic_dataset.load_demo_details()
            demo["card"][name] = value
            with patch.object(synthetic_dataset, "_DEMO_DETAILS") as path:
                path.read_text.return_value = json.dumps(demo)
                with self.assertRaises(synthetic_dataset.DatasetError) as error:
                    synthetic_dataset.load_demo_details()
                self.assertEqual(str(error.exception), "Synthetic vault dataset is invalid.")

    def test_manifest_has_distinct_notes_duplicate_titles_and_summary_only_records(self):
        dataset = synthetic_dataset.load_dataset()
        notes = [item for item in dataset.values() if item["kind"] == "secure_note"]
        duplicates = [item for item in notes if item["title"] == "Shared title"]

        self.assertEqual(len(dataset), 5)
        self.assertEqual(len(notes), 3)
        self.assertEqual(len(duplicates), 2)
        self.assertEqual(len({item["notes"] for item in duplicates}), 2)
        self.assertTrue(
            dataset["synthetic-note-unicode"]["title"] == "Café 東京 🐣"
            and dataset["synthetic-note-unicode"]["notes"] == "Synthetic Unicode detail. Mañana, 東京, 🐣.",
            "Unicode title or note body was changed",
        )
        self.assertEqual(
            {item["kind"] for item in dataset.values()} - {"secure_note"},
            {"card", "identity"},
        )

    def test_selection_uses_fixture_keys_after_reordering(self):
        dataset = synthetic_dataset.load_dataset()
        reordered = dict(reversed(dataset.items()))
        first = "synthetic-note-north"
        second = "synthetic-note-south"

        self.assertTrue(reordered[first]["title"] == reordered[second]["title"])
        self.assertTrue(reordered[first]["notes"] != reordered[second]["notes"])
        self.assertTrue(reordered[first] == dataset[first], "selected a different item")
        self.assertTrue(reordered[second] == dataset[second], "selected a different item")

    def test_fresh_load_resets_mutations_and_isolates_snapshots(self):
        baseline = synthetic_dataset.load_dataset()
        changed = synthetic_dataset.load_dataset()
        key = "synthetic-note-north"
        title = baseline[key]["title"]
        changed[key]["title"] = "Changed in one snapshot"
        changed.pop("synthetic-card")

        self.assertTrue(baseline[key]["title"] == title, "snapshots shared item state")
        self.assertIn("synthetic-card", baseline)
        restored = synthetic_dataset.load_dataset()
        self.assertTrue(restored == baseline, "reset changed dataset")
        self.assertTrue(list(restored) == list(baseline), "reset changed manifest order")

    def test_failures_use_fixed_diagnostics_without_input_or_path(self):
        marker = "PRIVATE_INPUT_MARKER"
        cases = (
            ('{"title": "' + marker, "Synthetic vault dataset is invalid."),
            (
                '[{"id":"synthetic-note-north","kind":"secure_note",'
                '"title":"Seed","notes":"Seed", "token":"' + marker + '"}]',
                "Synthetic vault dataset is invalid.",
            ),
            (
                '[{"id":"synthetic-duplicate","kind":"card","title":"Seed"},'
                '{"id":"synthetic-duplicate","kind":"identity","title":"' + marker + '"}]',
                "Synthetic vault dataset is invalid.",
            ),
            (
                '[{"id":"synthetic-card","kind":"card","title":"' + marker + '","title":"Seed"}]',
                "Synthetic vault dataset is invalid.",
            ),
            (None, "Synthetic vault dataset is unavailable."),
        )

        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / marker
            for index, (data, expected) in enumerate(cases):
                with self.subTest(case=index), patch.object(synthetic_dataset, "_MANIFEST", path):
                    if data is not None:
                        path.write_text(data, encoding="utf-8")
                    stdout = io.StringIO()
                    stderr = io.StringIO()
                    with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
                        with self.assertRaises(synthetic_dataset.DatasetError) as caught:
                            synthetic_dataset.load_dataset()
                    error = caught.exception
                    diagnostic = "".join(traceback.format_exception(type(error), error, error.__traceback__))
                    self.assertTrue(str(error) == expected, "diagnostic category changed")
                    self.assertTrue(marker not in diagnostic, "exception disclosed input or path")
                    self.assertIsNone(error.__context__)
                    self.assertTrue(stdout.getvalue() == "", "loader printed to stdout")
                    self.assertTrue(stderr.getvalue() == "", "loader printed to stderr")
                    if data is not None:
                        path.unlink()


if __name__ == "__main__":
    unittest.main()
