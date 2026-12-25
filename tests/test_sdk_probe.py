"""Repository boundary for the opt-in offline SDK development probe (#4).

The probe package is test-only: its ordinary build graph must have no
dependencies at all, the pinned SDK may only enter through dev-dependencies,
and the SDK graph may only be built behind an explicit off-by-default feature
on a single test target. These checks fail before the probe exists and keep
the boundary from silently widening later.
"""

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
PROBE_DIR = ROOT / "crates" / "sdk-development-probe"
MANIFEST = PROBE_DIR / "Cargo.toml"
LOCK = PROBE_DIR / "Cargo.lock"
SDK_REV = "578f543ffa90d7bab18e6c3822fd361d541c10fc"
SDK_GIT = "https://github.com/deephatch/sdk-internal"
FEATURE = "sdk-development-probe"
TEST_TARGET = "offline_sdk_probe"
# Selected versions for the pinned synthetic SDK graphs. Tracking the
# unmaintained chrono version here does not waive the release gate in #4.
PINNED_VERSIONS = {
    "serde_json": "1.0.157",
    "url": "2.5.9",
    "base64": "0.23.1",
    "chrono": "0.4.45",
    "jiff": "0.2.38",
    "p521": "0.14.1",
}


def section(manifest, name):
    """Return the body of a `[section]` block, or None when absent."""
    match = re.search(
        r"(?ms)^\[%s\]\s*$(.*?)(?=^\[|\Z)" % re.escape(name), manifest
    )
    return None if match is None else match.group(1)


def dev_dependency_names(manifest):
    body = section(manifest, "dev-dependencies") or ""
    return [line.split("=", 1)[0].strip() for line in body.splitlines() if line.strip()]


class ProbeManifestBoundary(unittest.TestCase):
    def setUp(self):
        self.assertTrue(MANIFEST.is_file(), "probe manifest is missing")
        self.manifest = MANIFEST.read_text(encoding="utf-8")

    def test_package_is_unpublishable_gpl_and_forbids_unsafe(self):
        package = section(self.manifest, "package")
        if package is None:
            self.fail("probe manifest has no [package] section")
        self.assertRegex(package, r'(?m)^publish\s*=\s*false\s*$')
        self.assertRegex(package, r'(?m)^license\s*=\s*"GPL-3\.0-only"\s*$')
        self.assertRegex(package, r'(?m)^edition\s*=\s*"2024"\s*$')
        self.assertRegex(package, r'(?m)^rust-version\s*=\s*"1\.94\.0"\s*$')
        lints = section(self.manifest, "lints.rust")
        if lints is None:
            self.fail("probe manifest has no [lints.rust] section")
        self.assertRegex(lints, r'(?m)^unsafe_code\s*=\s*"forbid"\s*$')

    def test_ordinary_build_graph_has_no_dependencies(self):
        for banned in ("dependencies", "build-dependencies"):
            self.assertIsNone(
                section(self.manifest, banned),
                "probe declares [%s]; only dev-dependencies are allowed" % banned,
            )
        self.assertIsNotNone(
            section(self.manifest, "dev-dependencies"),
            "probe manifest has no [dev-dependencies] section",
        )

    def test_sdk_enters_only_as_dev_dependency_at_the_exact_rev(self):
        for crate in ("bitwarden-auth", "bitwarden-core", "bitwarden-crypto",
                      "bitwarden-vault"):
            pattern = re.compile(
                r"(?m)^%s\s*=\s*\{[^}]*git\s*=\s*\"%s\"[^}]*"
                r"rev\s*=\s*\"%s\"[^}]*default-features\s*=\s*false[^}]*\}\s*$"
                % (re.escape(crate), re.escape(SDK_GIT), SDK_REV)
            )
            self.assertIsNotNone(
                pattern.search(self.manifest),
                "%s dev-dependency must pin %s at %s with default features off"
                % (crate, SDK_GIT, SDK_REV),
            )

    def test_local_and_registry_dev_dependencies_stay_reviewed(self):
        body = section(self.manifest, "dev-dependencies") or ""
        self.assertRegex(
            body,
            r'(?m)^deephatch-core\s*=\s*\{\s*path\s*=\s*"\.\./\.\."\s*\}\s*$',
        )
        self.assertRegex(
            body,
            r'(?m)^deephatch-prelogin\s*=\s*\{\s*path\s*=\s*"\.\./prelogin"'
            r'[^}]*features\s*=\s*\[\s*"vaultwarden-loopback-login-fixture"\s*\]'
            r"[^}]*\}\s*$",
        )
        self.assertRegex(body, r'(?m)^serde_json\s*=\s*"=1\.0\.157"\s*$')
        self.assertRegex(body, r'(?m)^url\s*=\s*"=2\.5\.9"\s*$')
        self.assertEqual(
            sorted(dev_dependency_names(self.manifest)),
            [
                "bitwarden-auth",
                "bitwarden-core",
                "bitwarden-crypto",
                "bitwarden-vault",
                "deephatch-core",
                "deephatch-prelogin",
                "serde_json",
                "url",
            ],
            "probe dev-dependency set must not grow without review",
        )


class ProbeOptInGate(unittest.TestCase):
    def setUp(self):
        self.assertTrue(MANIFEST.is_file(), "probe manifest is missing")
        self.manifest = MANIFEST.read_text(encoding="utf-8")

    def test_feature_is_declared_empty_and_off_by_default(self):
        features = section(self.manifest, "features")
        self.assertIsNotNone(features, "probe manifest has no [features] section")
        self.assertRegex(features, r'(?m)^%s\s*=\s*\[\s*\]\s*$' % FEATURE)
        self.assertIsNone(
            re.search(r"(?m)^default\s*=", features),
            "probe must not declare default features",
        )

    def test_single_test_target_requires_the_opt_in_feature(self):
        targets = re.findall(
            r"(?ms)^\[\[test\]\]\s*$(.*?)(?=^\[\[|\Z)", self.manifest
        )
        self.assertEqual(
            len(targets), 1, "probe must declare exactly one [[test]] target"
        )
        target = targets[0]
        self.assertRegex(target, r'(?m)^name\s*=\s*"%s"\s*$' % TEST_TARGET)
        self.assertRegex(
            target, r'(?m)^required-features\s*=\s*\[\s*"%s"\s*\]\s*$' % FEATURE
        )

    def test_probe_is_not_a_workspace_member_or_app_dependency(self):
        for manifest in (ROOT / "Cargo.toml", ROOT / "src-tauri" / "Cargo.toml"):
            text = manifest.read_text(encoding="utf-8")
            self.assertNotIn("sdk-development-probe", text)
            self.assertNotIn("sdk-internal", text)
        root_lock = (ROOT / "Cargo.lock").read_text(encoding="utf-8")
        self.assertNotIn("bitwarden", root_lock)
        self.assertNotIn("sdk-internal", root_lock)
        self.assertNotIn("sdk-development-probe", root_lock)


class ProbeLockfile(unittest.TestCase):
    def test_lockfile_pins_the_selected_resolution(self):
        self.assertTrue(
            LOCK.is_file(),
            "probe lockfile is missing; commit-ready resolution is required",
        )
        lock = LOCK.read_text(encoding="utf-8")
        sdk_sources = lock.count('source = "git+%s?rev=%s' % (SDK_GIT, SDK_REV))
        self.assertGreaterEqual(
            sdk_sources,
            4,
            "probe lock must source the four bitwarden crates from the pinned rev",
        )
        for crate in ("bitwarden-auth", "bitwarden-core", "bitwarden-crypto",
                      "bitwarden-vault"):
            entry = re.search(
                r"(?ms)^name = \"%s\"$(.*?)(?=^name = |\Z)" % crate, lock
            )
            if entry is None:
                self.fail("lock is missing %s" % crate)
            self.assertIn(SDK_GIT, entry.group(1))
        for crate, version in PINNED_VERSIONS.items():
            entry = re.search(
                r'(?m)^name = "%s"\s*\nversion = "([^"]+)"' % re.escape(crate),
                lock,
            )
            if entry is None:
                self.fail("lock is missing %s" % crate)
            self.assertEqual(
                entry.group(1),
                version,
                "%s moved off the selected resolution" % crate,
            )

    def test_probe_and_client_graphs_have_one_source_and_fixed_p521(self):
        expected = f'source = "git+{SDK_GIT}?rev={SDK_REV}#{SDK_REV}"'
        for path in (
            PROBE_DIR,
            ROOT / "crates" / "sdk-live-fixture-probe",
            ROOT / "crates" / "synthetic-client",
            ROOT / "src-tauri" / "native-live",
            ROOT / "crates" / "synthetic-totp",
            ROOT / "src-tauri" / "sample-otp",
            ROOT / "dev" / "vaultwarden" / "seed",
        ):
            with self.subTest(path=path):
                lock = (path / "Cargo.lock").read_text(encoding="utf-8")
                packages = lock.split("[[package]]")[1:]
                sdk = [p for p in packages if re.search(r'(?m)^name = "bitwarden-', p)]
                self.assertTrue(sdk, "missing SDK dependencies")
                self.assertEqual(
                    [line for line in lock.splitlines() if "git+" in line],
                    [expected] * len(sdk),
                )
                manifest = (path / "Cargo.toml").read_text(encoding="utf-8")
                if path.parent.name != "src-tauri":
                    pins = [line for line in manifest.splitlines() if line.startswith("bitwarden-")]
                    self.assertTrue(pins)
                    for pin in pins:
                        self.assertIn(f'git = "{SDK_GIT}"', pin)
                        self.assertIn(f'rev = "{SDK_REV}"', pin)
                        self.assertIn("default-features = false", pin)
                logging = next(p for p in sdk if 'name = "bitwarden-logging"' in p)
                self.assertIn(' "jiff",', logging)
                self.assertNotIn(' "chrono",', logging)
                self.assertIn('name = "jiff"\nversion = "0.2.38"', lock)
                for package in sdk:
                    self.assertIn(expected, package.splitlines())
                self.assertEqual(
                    re.findall(r'(?m)^name = "p521"\nversion = "([^"]+)"', lock),
                    [PINNED_VERSIONS["p521"]],
                )

        preview_lock = (ROOT / "src-tauri" / "Cargo.lock").read_text(encoding="utf-8")
        self.assertNotIn("sdk-internal", preview_lock)
        self.assertNotIn("bitwarden-", preview_lock)


class ProbeDocumentation(unittest.TestCase):
    def test_readme_documents_exact_commands_and_limits(self):
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        for command in (
            "cargo tree --manifest-path crates/sdk-development-probe/Cargo.toml"
            " --locked -e normal,build",
            "cargo test --manifest-path crates/sdk-development-probe/Cargo.toml"
            " --locked --offline",
            "cargo test --manifest-path crates/sdk-development-probe/Cargo.toml"
            " --locked --features %s" % FEATURE,
        ):
            self.assertIn(command, readme, "README is missing exact command")
        self.assertIn("crates/sdk-development-probe", readme)
        self.assertIn(SDK_REV, readme)
        self.assertIn("https://github.com/deephatch/deephatch/issues/4", readme)
        self.assertIn("synthetic", readme.lower())
        self.assertIn("RUSTSEC-2026-0543", readme)


class LiveProbeBoundary(unittest.TestCase):
    def test_live_probe_is_a_separate_unpublishable_opt_in_test(self):
        manifest = ROOT / "crates" / "sdk-live-fixture-probe" / "Cargo.toml"
        self.assertTrue(manifest.is_file())
        text = manifest.read_text(encoding="utf-8")
        self.assertRegex(section(text, "package") or "", r"(?m)^publish\s*=\s*false\s*$")
        self.assertIsNone(section(text, "dependencies"))
        self.assertIsNone(section(text, "build-dependencies"))
        self.assertNotRegex(section(text, "features") or "", r"(?m)^default\s*=")
        self.assertRegex(text, r'(?m)^required-features\s*=\s*\["live-synthetic-fixture-probe"\]$')
        for path in (ROOT / "Cargo.toml", ROOT / "src-tauri" / "Cargo.toml", MANIFEST, *sorted((ROOT / ".github" / "workflows").glob("*.yml"))):
            with self.subTest(path=path):
                self.assertNotIn("sdk-live-fixture-probe", path.read_text(encoding="utf-8"))
                self.assertNotIn("live-synthetic-fixture-probe", path.read_text(encoding="utf-8"))

    def test_live_entry_point_requires_ignored_test_and_explicit_opt_in(self):
        file = ROOT / "crates" / "sdk-live-fixture-probe" / "probe.rs"
        source = file.read_text(encoding="utf-8")
        self.assertRegex(source, r'(?m)^#\[ignore = "[^"\n]+"\]\nfn live_synthetic_sign_in_read_one_note_then_lock\(')
        self.assertIn('env::var_os("DEEPHATCH_RUN_LIVE_SYNTHETIC_FIXTURE")', source)


if __name__ == "__main__":
    unittest.main()
