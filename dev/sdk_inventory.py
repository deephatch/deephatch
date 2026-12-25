"""Reproduce #4 desktop Cargo metadata evidence without running build scripts."""

import argparse
from collections import defaultdict, deque
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "docs/sdk-inventory.json"
PIN = "578f543ffa90d7bab18e6c3822fd361d541c10fc"
SOURCES = {
    "registry": "registry+https://github.com/rust-lang/crates.io-index",
    "sdk": f"git+https://github.com/deephatch/sdk-internal?rev={PIN}#{PIN}",
}
LOCAL = {
    "deephatch-nsworkspace": "vendor/nsworkspace-0.2.0/Cargo.toml",
    "deephatch-core": "Cargo.toml",
    "deephatch-desktop": "src-tauri/Cargo.toml",
    "deephatch-native-live": "src-tauri/native-live/Cargo.toml",
    "deephatch-synthetic-client": "crates/synthetic-client/Cargo.toml",
    "deephatch-fixture-prelogin": "crates/fixture-prelogin/Cargo.toml",
    "deephatch-prelogin": "crates/prelogin/Cargo.toml",
}
TARGETS = {
    "mac": "aarch64-apple-darwin",
    "linux": "x86_64-unknown-linux-gnu",
    "win": "x86_64-pc-windows-msvc",
}
PROFILES = {
    "default": ("deephatch-desktop", ""),
    "live": ("deephatch-native-live", "native-live"),
    "quick": ("deephatch-native-live", "mac-quick-access"),
}


def require(ok):
    if not ok:
        raise ValueError("unexpected metadata")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def lock_digest(manifest):
    return digest((ROOT / manifest).with_name("Cargo.lock").read_bytes().replace(b"\r\n", b"\n"))


def metadata(manifest, feature, target):
    command = ["cargo", "metadata", "--format-version", "1", "--locked", "--offline",
               "--manifest-path", manifest, "--filter-platform", target]
    if feature:
        command.extend(["--features", feature])
    result = subprocess.run(command, cwd=ROOT, capture_output=True, check=True, timeout=120)
    return json.loads(result.stdout)


def source_key(pkg):
    if pkg["source"] is None:
        relative = LOCAL[pkg["name"]]
        require(Path(pkg["manifest_path"]).resolve() == ROOT / relative)
        return "local"
    for label, source in SOURCES.items():
        if pkg["source"] == source:
            return label
    raise ValueError("unreviewed source")


def identifier(value):
    require(re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.+-]*", value))
    return value


def declaration(pkg):
    license_text = pkg["license"]
    if license_text is not None:
        # Preserve spelling including Cargo's legacy slash syntax. Never copy
        # manifest paths, license file paths or arbitrary text into the report.
        require(re.fullmatch(r"[A-Za-z0-9().+ -]+", license_text)
                or license_text in {"Apache-2.0 / MIT", "MIT/Apache-2.0", "Unlicense/MIT"})
    return {"source": source_key(pkg), "license": license_text,
            "license_file": bool(pkg["license_file"])}


def review_paths(root, edges):
    """One deterministic shortest route per tracked package, including build edges."""
    children = defaultdict(set)
    for parent, child, _ in edges:
        children[parent].add(child)
    pending = deque([[root]])
    seen = set()
    paths = {}
    while pending:
        path = pending.popleft()
        key = path[-1]
        if key in seen:
            continue
        seen.add(key)
        if key.split("@")[0] in {"bitwarden-core", "bitwarden-crypto", "chrono", "jiff", "p521"}:
            paths[key] = path
        for child in sorted(children[key]):
            pending.append(path + [child])
    return paths


def project(data, root_name, feature):
    require(data["version"] == 1)
    graph = data["resolve"]
    nodes = {n["id"]: n for n in graph["nodes"]}
    packages = {p["id"]: p for p in data["packages"]}
    require(len(nodes) == len(graph["nodes"]) and len(packages) == len(data["packages"]))
    require(nodes.keys() == packages.keys())
    root = graph["root"]
    require(packages[root]["name"] == root_name and source_key(packages[root]) == "local")
    require((feature or "default") in nodes[root]["features"])
    keys = {i: identifier(p["name"]) + "@" + identifier(p["version"])
            for i, p in packages.items()}
    require(len(set(keys.values())) == len(keys))

    records = {}
    edges = []
    pending = [root]
    while pending:
        current = pending.pop()
        key = keys[current]
        if key in records:
            continue
        node, pkg = nodes[current], packages[current]
        record = declaration(pkg)
        require(pkg["name"].startswith("bitwarden-") == (record["source"] == "sdk"))
        record["features"] = sorted(identifier(f) for f in node["features"])
        records[key] = record
        for dep in node["deps"]:
            require(dep["dep_kinds"])
            pending.append(dep["pkg"])
            for kind in dep["dep_kinds"]:
                require(kind["kind"] in (None, "build"))
                edges.append((key, keys[dep["pkg"]], kind["kind"] or "normal"))
    require(len(records) == len(nodes))
    sdk_count = sum(r["source"] == "sdk" for r in records.values())
    require(bool(sdk_count) == bool(feature))
    normalized = json.dumps([records, sorted(edges)], sort_keys=True, separators=(",", ":"))
    return records, {"packages": len(records), "sdk_packages": sdk_count,
                     "resolved_sha256": digest(normalized.encode()),
                     "review_paths": review_paths(keys[root], edges)}


def inventory():
    profiles = {}
    graphs = {}
    packages = {}
    for profile, (root, feature) in PROFILES.items():
        manifest = LOCAL[root]
        profiles[profile] = {"manifest": manifest, "feature": feature or None,
                             "lock_lf_sha256": lock_digest(manifest)}
        for platform, target in TARGETS.items():
            name = profile + "-" + platform
            records, graphs[name] = project(metadata(manifest, feature, target), root, feature)
            for key, row in records.items():
                features = row.pop("features")
                package = packages.setdefault(key, {**row, "selections": []})
                require(all(package[k] == value for k, value in row.items()))
                # Combine targets with identical resolved features for this package.
                groups = package["selections"]
                group = next((g for g in groups if g["features"] == features), None)
                if group is None:
                    group = {"graphs": [], "features": features}
                    groups.append(group)
                group["graphs"].append(name)
        require(profiles[profile]["lock_lf_sha256"] == lock_digest(manifest))
    return {"profiles": profiles, "targets": TARGETS, "sources": SOURCES,
            "local_manifests": LOCAL, "graphs": graphs, "packages": packages}


def render(data):
    # One package per line keeps feature and license drift reviewable.
    header = json.dumps({k: v for k, v in data.items() if k != "packages"},
                        indent=2, sort_keys=True)
    rows = [f"    {json.dumps(k)}: {json.dumps(v, sort_keys=True)}"
            for k, v in sorted(data["packages"].items())]
    return header[:-2] + ',\n  "packages": {\n' + ",\n".join(rows) + "\n  }\n}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="replace the local inventory")
    args = parser.parse_args()
    try:
        expected = render(inventory())
        if args.write:
            OUTPUT.write_bytes(expected.encode())
        elif OUTPUT.read_text(encoding="utf-8") != expected:
            print("Desktop inventory differs. Inspect the dependency changes.")
            return 1
    except (OSError, subprocess.SubprocessError, KeyError, TypeError, ValueError):
        print("Inventory unavailable. Check the offline cache, pinned sources and graph shape.")
        return 2
    print("Desktop dependency metadata recorded." if args.write else "Desktop inventory matches.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
