"""The native smoke runner must launch the selected Cargo artifact, not a guessed path."""

import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import run_desktop_smoke as smoke


class SmokeArtifactTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        self.manifest = self.root / "src-tauri" / "Cargo.toml"
        self.manifest.parent.mkdir()
        self.manifest.touch()
        self.executable = self.root / "custom target" / "debug" / "deephatch-desktop.exe"
        self.executable.parent.mkdir(parents=True)
        self.executable.touch()

    def artifact(self, **overrides):
        return {
            "reason": "compiler-artifact",
            "manifest_path": str(self.manifest),
            "target": {"name": "deephatch-desktop", "kind": ["bin"]},
            "features": ["custom-protocol", "shell-smoke"],
            "executable": str(self.executable),
            "fresh": True,
            **overrides,
        }

    def select(self, *messages):
        return smoke.smoke_executable("\n".join(map(json.dumps, messages)), self.manifest)

    def test_selects_exact_artifact_even_if_cargo_uses_a_custom_target_dir(self):
        self.assertEqual(
            self.select(
                self.artifact(features=["custom-protocol"]),
                self.artifact(manifest_path=str(self.root / "other" / "Cargo.toml")),
                self.artifact(),
                {"reason": "build-finished", "success": True},
            ),
            self.executable,
        )

    def test_rejects_missing_ambiguous_or_relative_artifacts(self):
        for messages in (
            (),
            (self.artifact(features=["default"]),),
            (self.artifact(features="shell-smoke"),),
            (self.artifact(), self.artifact()),
            (self.artifact(executable="target/debug/deephatch-desktop"),),
            (self.artifact(executable=str(self.root / "missing")),),
        ):
            with self.subTest(messages=messages), self.assertRaisesRegex(SystemExit, "Cargo did not report one"):
                self.select(*messages)

    def test_failed_cargo_build_does_not_launch_the_reported_artifact(self):
        with patch.object(smoke.subprocess, "run", side_effect=subprocess.CalledProcessError(101, ["cargo"])), \
             patch.object(smoke, "run") as launch:
            with self.assertRaisesRegex(SystemExit, "Cargo failed"):
                smoke.main(["--offline"])
            launch.assert_not_called()

    def test_entry_point_builds_the_exact_feature_before_launch(self):
        repo_manifest = Path(smoke.__file__).resolve().parents[1] / "src-tauri" / "Cargo.toml"
        output = json.dumps(self.artifact(manifest_path=str(repo_manifest)))
        with patch.object(smoke.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, stdout=output)) as build, \
             patch.object(smoke, "run") as launch:
            smoke.main(["--offline"])
            cmd = build.call_args.args[0]
            self.assertEqual(cmd, [
                "cargo", "build", "--manifest-path", str(repo_manifest), "--locked", "--features", "shell-smoke",
                "--bin", "deephatch-desktop", "--message-format=json-render-diagnostics", "--offline",
            ])
            self.assertTrue(build.call_args.kwargs["check"])
            launch.assert_called_once_with(self.executable)


if __name__ == "__main__":
    unittest.main()
