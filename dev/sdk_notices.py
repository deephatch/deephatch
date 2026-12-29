"""Compare the #4 Mac Quick Access graph with an external notice packet, offline."""

from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

from dev import sdk_inventory as inv


ROOT, FEATURE = inv.PROFILES["quick"]
TARGET = inv.TARGETS["mac"]
MANIFEST = inv.LOCAL[ROOT]
# Updating the packet requires separate review of its index and evidence.
INDEX_SHA256 = "938e1cd87ec70f9778609d38e1e34c865182f66a4fae193fedd817213c657815"


def active_packages():
    result = subprocess.run([
        "cargo", "tree", "--locked", "--offline", "--edges", "normal,build",
        "--manifest-path", MANIFEST, "--target", TARGET, "--features", FEATURE,
        "--prefix", "none", "--format", "{p}", "--color", "never",
    ], cwd=inv.ROOT, capture_output=True, text=True, check=True, timeout=120)
    active = set()
    for line in result.stdout.splitlines():
        match = re.fullmatch(r"([A-Za-z0-9_-]+) v([A-Za-z0-9_.+-]+)(?: .*)?", line)
        inv.require(match)
        active.add(match[1] + "@" + match[2])
    inv.require(active)
    return sorted(active)


def projection():
    lock = (inv.ROOT / MANIFEST).with_name("Cargo.lock").read_bytes()
    checksums = {p["name"] + "@" + p["version"]: p["checksum"]
                 for p in tomllib.loads(lock.decode())["package"]
                 if p.get("source") == inv.SOURCES["registry"]}
    records, graph = inv.project(inv.metadata(MANIFEST, FEATURE, TARGET), ROOT, FEATURE)
    inventory = inv.OUTPUT.read_bytes()
    inv.require(graph == json.loads(inventory)["graphs"]["quick-mac"])
    return (records, graph["resolved_sha256"], active_packages(), checksums,
            inv.digest(inventory), inv.digest(lock))


def read_file(path):
    inv.require(not path.is_symlink() and path.is_file())
    return path.read_bytes()


def verify(packet):
    raw = read_file(packet / "index.json")
    inv.require(inv.digest(raw) == INDEX_SHA256)
    index = json.loads(raw)
    records, graph_hash, active, checksums, inventory_hash, lock_hash = projection()
    inv.require(index["profiles"] == ["quick-mac"] and index["target"] == TARGET)
    inv.require(index["inventory_sha256"] == inventory_hash and index["lock_sha256"] == lock_hash)
    inv.require(index["sdk"] == inv.PIN and sorted(index["packages"]) == active)
    inv.require(set(active) <= records.keys())
    active_hash = inv.digest("".join(key + "\n" for key in active).encode())
    inv.require(active_hash == index["active_sha256"])
    inv.require(json.loads(read_file(packet / "active.json")) == {
        "active": active, "active_sha256": active_hash, "metadata_graph_sha256": graph_hash,
        "metadata_only": sorted(records.keys() - set(active)), "target": TARGET, "feature": FEATURE,
    })

    inv.require(not (packet / "documents").is_symlink())
    documents = set()
    counts = Counter()
    for key, row in index["packages"].items():
        inv.require(row["source"] == records[key]["source"])
        inv.require(row["declaration"] == records[key]["license"])
        if row["source"] == "registry":
            inv.require(row["archive_sha256"] == checksums[key])
        counts[row["status"]] += 1
        references = list(row["documents"])
        if "embedded_header" in row:
            references.append(row["embedded_header"])
        inv.require(references)
        for ref in references:
            expected = ref["sha256"]
            inv.require(re.fullmatch("[0-9a-f]{64}", expected))
            inv.require(ref["copy"] == "documents/" + expected + ".txt")
            data = read_file(packet / ref["copy"])
            inv.require(len(data) == ref["bytes"] and inv.digest(data) == expected)
            if row["source"] == "local":
                inv.require(ref["path"] in ("LICENSE", "vendor/nsworkspace-0.2.0/LICENSE"))
                inv.require(read_file(inv.ROOT / ref["path"]) == data)
            documents.add(expected)
    inv.require(len(documents) == index["distinct_documents"] and counts == index["counts"])
    return len(active), len(documents), counts


def main(args):
    if len(args) != 1:
        print("Usage: python3 -B -m dev.sdk_notices PACKET_DIRECTORY")
        return 2
    try:
        active, documents, counts = verify(Path(args[0]))
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print("Evidence missing or changed. Check the packet, inventory and offline Cargo cache.")
        return 1
    print(f"Mac Quick Access matches the reviewed index. {active} active packages, {documents} distinct documents.")
    print(", ".join(f"{name}={count}" for name, count in sorted(counts.items())))
    print("Evidence comparison only. Gaps remain open.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
