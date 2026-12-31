"""Manual hosted SDK qualification. Never launch a client or contact a fixture."""

import os
from pathlib import Path
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
CLIENT = "crates/synthetic-client"
NATIVE = "src-tauri/native-live"
TARGETS = {
    "Windows": "x86_64-pc-windows-msvc",
    "Linux": "x86_64-unknown-linux-gnu",
    "macOS": "aarch64-apple-darwin",
}
URL = "https://github.com/deephatch/sdk-internal"
PIN = "578f543ffa90d7bab18e6c3822fd361d541c10fc"
SDK = f"git+{URL}?rev={PIN}#{PIN}"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
REQUIRED = {"bitwarden-core", "bitwarden-crypto"}


def verify_sources(deps, packages):
    for name in REQUIRED:
        dep = deps.get(name, {})
        if (dep.get("git") != URL or dep.get("rev") != PIN
                or set(dep) - {"git", "rev", "optional", "default-features", "features"}):
            raise ValueError("Unexpected SDK manifest origin")
    sdk_names = set()
    for package in packages:
        name, source = package["name"], package.get("source")
        if name.startswith("bitwarden-"):
            if source != SDK:
                raise ValueError("Unexpected locked SDK origin")
            sdk_names.add(name)
        elif source != REGISTRY and not (source is None and name.startswith("deephatch-")):
            raise ValueError("Unexpected dependency origin")
    if not REQUIRED <= sdk_names:
        raise ValueError("Missing locked SDK packages")


def reject_overrides(section):
    if isinstance(section, dict):
        if {"patch", "replace", "git"} & section.keys():
            raise ValueError("Unexpected dependency override or extra Git source")
        for value in section.values():
            reject_overrides(value)


def preflight():
    # The only Git dependencies allowed in the local graph are the two
    # direct SDK entries. Check those separately against the exact pin.
    with (ROOT / CLIENT / "Cargo.toml").open("rb") as manifest:
        client = tomllib.load(manifest)
    deps = {name: client["dependencies"].pop(name) for name in REQUIRED}
    reject_overrides(client)
    for directory in (".", "crates/prelogin", "crates/fixture-prelogin", "src-tauri", NATIVE,
                      "vendor/nsworkspace-0.2.0"):
        with (ROOT / directory / "Cargo.toml").open("rb") as manifest:
            reject_overrides(tomllib.load(manifest))
    for directory in (CLIENT, NATIVE):
        with (ROOT / directory / "Cargo.lock").open("rb") as lock:
            verify_sources(deps, tomllib.load(lock)["package"])


def verify_tree(tree):
    versions = {}
    for line in tree.splitlines():
        if line.strip() in {"", "[build-dependencies]", "[dev-dependencies]"}:
            continue
        name, version, *_ = line.split()
        versions.setdefault(name, set()).add(version)
    if "dispatch" in versions:
        raise ValueError("Unexpected legacy dispatch dependency")
    if not REQUIRED <= versions.keys() or "chrono" in versions or versions.get("p521") != {"v0.14.1"}:
        raise ValueError("Expected active SDK with only p521 0.14.1 and no Chrono")


def qualify(host):
    target = TARGETS[host]
    preflight()
    jobs = [(CLIENT, "live-synthetic-collection")]
    if host != "Windows":
        jobs.extend([(NATIVE, "native-live"), (NATIVE, "synthetic-logins")])
    if host == "macOS":
        jobs.append((NATIVE, "mac-quick-access"))

    cargo = ["cargo", "+1.100.1"]
    fetched = set()
    for directory, feature in jobs:
        print(f"Qualifying {target} / {feature}", flush=True)
        args = ["--locked", "--manifest-path", f"{directory}/Cargo.toml", "--target", target]
        if directory not in fetched:
            subprocess.run([*cargo, "fetch", *args], cwd=ROOT, check=True)
            fetched.add(directory)
        args += ["--offline", "--features", feature]
        edges = "normal,build,dev" if directory == CLIENT else "normal,build"
        tree = subprocess.run(
            [*cargo, "tree", *args, "--color", "never", "--prefix", "none", "--edges", edges],
            cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8",
        )
        verify_tree(tree.stdout)
        action = ["test", "--lib"] if directory == CLIENT else ["build"]
        subprocess.run([*cargo, *action, *args], cwd=ROOT, check=True)


if __name__ == "__main__":
    qualify(os.environ["RUNNER_OS"])
