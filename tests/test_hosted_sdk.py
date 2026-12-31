"""Exercise the manual SDK gate without running Cargo or contacting a service."""

from pathlib import Path
import unittest
from unittest.mock import patch

from dev import hosted_sdk as gate


ROOT = Path(__file__).resolve().parents[1]
TREE = "bitwarden-core v1.0.0\nbitwarden-crypto v1.0.0\np521 v0.14.1\n"


class HostedSdkTests(unittest.TestCase):
    def test_protected_manual_only(self):
        text = (ROOT / ".github/workflows/hosted-sdk.yml").read_text(encoding="utf-8")
        self.assertEqual(text.split("\non:\n")[1].split("\njobs:")[0].strip(),
                         "workflow_dispatch:\n\npermissions:\n  contents: read")
        self.assertIn("if: github.repository == 'deephatch/deephatch' && "
                      "github.ref == 'refs/heads/main' && github.ref_protected", text)
        self.assertIn("os: [ubuntu-24.04, macos-26, windows-2025]", text)
        self.assertIn("package-manager-cache: false", text)
        self.assertIn("persist-credentials: false", text)
        self.assertIn("ref: ${{ github.sha }}", text)
        self.assertIn("python -B dev/hosted_sdk.py", text)
        for forbidden in ("secrets.", "pull_request", "upload-artifact", "actions/cache", "continue-on-error"):
            self.assertNotIn(forbidden, text)

    def test_sources_before_fetch(self):
        url = "https://github.com/deephatch/sdk-internal"
        pin = "578f543ffa90d7bab18e6c3822fd361d541c10fc"
        source = f"git+{url}?rev={pin}#{pin}"
        deps = {name: {"git": url, "rev": pin} for name in ("bitwarden-core", "bitwarden-crypto")}
        packages = [{"name": name, "source": source} for name in deps]
        gate.verify_sources(deps, packages)
        for bad in (None, source + "0", source.replace("deephatch", "other"), gate.REGISTRY):
            with self.assertRaises(ValueError):
                gate.verify_sources(deps, packages + [{"name": "bitwarden-state", "source": bad}])
        with self.assertRaises(ValueError):
            gate.verify_sources(deps, packages[:1])
        deps["bitwarden-core"]["git"] += "-other"
        with self.assertRaises(ValueError):
            gate.verify_sources(deps, packages)

    def test_manifest_substitutions_fail_before_fetch(self):
        for section in ({"patch": {}}, {"replace": {}},
                        {"target": {"unix": {"dependencies": {"other": {"git": "elsewhere"}}}}}):
            with self.assertRaises(ValueError):
                gate.reject_overrides(section)

    def test_active_edges_only(self):
        gate.verify_tree(TREE)
        gate.verify_tree(TREE + "[build-dependencies]\ncc v1.0.0\n\n[dev-dependencies]\nserde v1.0.0")
        for bad in ("", TREE + "chrono v0.4.45 (*)\n", TREE + "p521 v0.14.0-rc.1\n",
                    TREE.replace("0.14.1", "0.14.10"), TREE.replace("bitwarden-core", "x")):
            with self.assertRaises(ValueError):
                gate.verify_tree(bad)

    @patch.object(gate, "preflight")
    @patch.object(gate.subprocess, "run")
    def test_locked_host_coverage(self, run, preflight):
        run.return_value.stdout = TREE
        for host, builds in (("Windows", []), ("Linux", ["native-live", "synthetic-logins"]),
                             ("macOS", ["native-live", "synthetic-logins", "mac-quick-access"])):
            run.reset_mock()
            gate.qualify(host)
            commands = [call.args[0] for call in run.call_args_list]
            self.assertTrue(all(call.kwargs["check"] for call in run.call_args_list))
            self.assertEqual([cmd[2] for cmd in commands if cmd[2] != "fetch"],
                             ["tree", "test"] + ["tree", "build"] * len(builds))
            self.assertEqual([cmd[cmd.index("--features") + 1] for cmd in commands
                              if cmd[2] in ("test", "build")], ["live-synthetic-collection", *builds])
            for cmd in commands:
                self.assertIn("--locked", cmd)
                self.assertNotIn("--release", cmd)
                self.assertEqual(cmd[cmd.index("--target") + 1], gate.TARGETS[host])
                if cmd[2] == "tree":
                    edges = "normal,build,dev" if "live-synthetic-collection" in cmd else "normal,build"
                    self.assertEqual(cmd[cmd.index("--edges") + 1], edges)
                self.assertEqual("--offline" in cmd, cmd[2] != "fetch")
                if cmd[2] == "test":
                    self.assertIn("--lib", cmd)
                    self.assertNotIn("--ignored", cmd)
        run.reset_mock()
        run.return_value.stdout = TREE + "chrono v0.4.45\n"
        with self.assertRaises(ValueError):
            gate.qualify("Linux")
        self.assertEqual([call.args[0][2] for call in run.call_args_list], ["fetch", "tree"])
        run.reset_mock()
        preflight.side_effect = ValueError
        with self.assertRaises(ValueError):
            gate.qualify("Linux")
        run.assert_not_called()
