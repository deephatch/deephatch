#!/usr/bin/env python3
"""Collect local CI pilot inventory on the Mac or Acer Linux host."""

import argparse
from dataclasses import dataclass, field
from datetime import datetime, timezone
import json
import math
import os
from pathlib import Path
import platform
import plistlib
import re
import stat
import subprocess
import uuid
from xml.parsers.expat import ExpatError


GIB = 1 << 30
MAC_DATA = "/System/Volumes/Data"
MAC_TARGETS = ["macos-arm64", "linux-arm64"]
ACER_TARGETS = ["linux-amd64", "windows-amd64"]
PENDING_GATES = [
    "advoura_interlock_unverified",
    "workload_isolation_unverified",
    "dispatch_authorization_unverified",
]


class Unavailable(ValueError):
    """A missing, ambiguous, or malformed local measurement."""


@dataclass
class Evidence:
    metrics: dict = field(default_factory=dict)
    holds: list = field(default_factory=list)

    def floor(self, name, value, minimum):
        self.metrics[name] = {"observed": value, "minimum": minimum}
        if value < minimum:
            self.holds.append(f"{name}_below_floor")

    def ceiling(self, name, value, maximum):
        self.metrics[name] = {"observed": value, "maximum": maximum}
        if value > maximum:
            self.holds.append(f"{name}_above_ceiling")


def command(*argv):
    return subprocess.run(
        argv, check=True, timeout=5, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env={"LC_ALL": "C"},
    ).stdout


def diskutil(*arguments):
    try:
        result = plistlib.loads(command("/usr/sbin/diskutil", *arguments))
    except (plistlib.InvalidFileException, ExpatError) as error:
        raise Unavailable from error
    if not isinstance(result, dict):
        raise Unavailable
    return result


def free_bytes(path_or_fd):
    fs = os.statvfs(path_or_fd)
    if fs.f_flag & os.ST_RDONLY or fs.f_frsize <= 0 or not 0 <= fs.f_bavail <= fs.f_blocks:
        raise Unavailable
    return fs.f_bavail * fs.f_frsize


def positive_integer(value):
    if type(value) is not int or value <= 0:
        raise Unavailable
    return value


def unique_match(pattern, text):
    matches = re.findall(pattern, text, re.MULTILINE)
    if len(matches) != 1:
        raise Unavailable
    return matches[0]


def volume_uuid(value):
    if not isinstance(value, str) or not re.fullmatch(
        r"[a-fA-F0-9]{8}(?:-[a-fA-F0-9]{4}){3}-[a-fA-F0-9]{12}", value
    ):
        raise Unavailable
    identity = uuid.UUID(value)
    if identity.int == 0:
        raise Unavailable
    return str(identity)


def mac_physical_disk(volume):
    container = volume.get("APFSContainerReference")
    if container is None:
        if volume.get("VirtualOrPhysical") != "Physical":
            raise Unavailable
        physical = volume.get("ParentWholeDisk")
    else:
        if re.fullmatch(r"disk[0-9]+", container) is None:
            raise Unavailable
        matches = [
            entry for entry in diskutil("apfs", "list", "-plist", container)["Containers"]
            if entry["ContainerReference"] == container
        ]
        if len(matches) != 1 or len(matches[0]["PhysicalStores"]) != 1:
            raise Unavailable
        store = matches[0]["PhysicalStores"][0]["DeviceIdentifier"]
        if re.fullmatch(r"disk[0-9]+s[0-9]+", store) is None:
            raise Unavailable
        physical = diskutil("info", "-plist", store).get("ParentWholeDisk")
    if not isinstance(physical, str) or re.fullmatch(r"disk[0-9]+", physical) is None:
        raise Unavailable
    return physical


def mac_volume(device, internal, expected_uuid=None):
    volume = diskutil("info", "-plist", device)
    mount = volume["MountPoint"]
    identity = volume_uuid(volume["VolumeUUID"])
    if (
        volume["Internal"] is not internal
        or (internal and mount != MAC_DATA)
        or (not internal and (Path(mount).parent != Path("/Volumes") or not os.path.ismount(mount)))
    ):
        raise Unavailable
    if expected_uuid is not None and identity != expected_uuid:
        raise Unavailable
    capacity = free_bytes(mount)
    mounted = diskutil("info", "-plist", mount)
    if (
        volume_uuid(mounted["VolumeUUID"]) != identity
        or mounted["Internal"] is not internal
        or mounted["MountPoint"] != mount
    ):
        raise Unavailable
    return capacity, mounted


def mac_iostat_msps(text, expected_disks):
    lines = [line.split() for line in text.splitlines() if line.strip()]
    if len(lines) != 4:
        raise Unavailable
    disks, header, _, sample = lines
    if (
        len(disks) != len(expected_disks)
        or set(disks) != expected_disks
        or header != ["blk", "xfr", "msps"] * len(disks)
        or len(sample) != len(header)
    ):
        raise Unavailable
    values = [float(value) for value in sample]
    if not all(math.isfinite(value) and value >= 0 for value in values):
        raise Unavailable
    return max(values[2::3])


def probe_mac(evidence, expected_uuid):
    try:
        installed = positive_integer(int(command("/usr/sbin/sysctl", "-n", "hw.memsize")))
        percentage = int(unique_match(
            r"^System-wide memory free percentage: ([0-9]{1,3})%$",
            command("/usr/bin/memory_pressure", "-Q").decode(),
        ))
        if percentage > 100:
            raise Unavailable
        evidence.metrics["memory_total_bytes"] = installed
        evidence.floor("memory_free_percent", percentage, 25)
    except (OSError, ValueError, subprocess.SubprocessError):
        evidence.holds.append("mac_memory_unavailable")

    volumes = []
    try:
        capacity, volume = mac_volume(MAC_DATA, internal=True)
        evidence.floor("mac_internal_free_bytes", capacity, 15 * GIB)
        volumes.append(volume)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        evidence.holds.append("mac_internal_volume_unverified")

    if expected_uuid is None:
        evidence.holds.append("mac_external_uuid_required")
    else:
        try:
            identity = volume_uuid(expected_uuid)
            capacity, volume = mac_volume(identity, internal=False, expected_uuid=identity)
            evidence.metrics["mac_external_uuid"] = identity
            evidence.floor("mac_external_free_bytes", capacity, 50 * GIB)
            volumes.append(volume)
        except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
            evidence.holds.append("mac_external_volume_unverified")

    try:
        disks = {mac_physical_disk(volume) for volume in volumes}
        if len(disks) != 2:
            raise Unavailable
        output = command(
            "/usr/sbin/iostat", "-d", "-o", "-I", "-c", "2", "-w", "1", "-n", "2",
            *sorted(disks),
        )
        # iostat reports msps even when its driver lacks timing counters.
        # Preserve the reported sample without treating zero as idle evidence.
        evidence.metrics["mac_iostat_reported_msps"] = mac_iostat_msps(output.decode(), disks)
        evidence.holds.append("mac_io_pressure_unverified")
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        evidence.holds.append("mac_io_pressure_unavailable")


def read_local(path):
    return Path(path).read_text(encoding="utf-8")


def linux_memory(text):
    total = int(unique_match(r"^MemTotal:[ \t]+([0-9]+) kB$", text)) * 1024
    available = int(unique_match(r"^MemAvailable:[ \t]+([0-9]+) kB$", text)) * 1024
    if not 0 <= available <= total or total == 0:
        raise Unavailable
    return total, available


def linux_io(text):
    results = {}
    for kind in ("some", "full"):
        sample = unique_match(
            rf"^{kind} avg10=([0-9]+\.[0-9]+) avg60=[0-9]+\.[0-9]+ "
            r"avg300=[0-9]+\.[0-9]+ total=[0-9]+$",
            text,
        )
        result = float(sample)
        if not 0 <= result <= 100:
            raise Unavailable
        results[kind] = result
    if results["full"] > results["some"]:
        raise Unavailable
    return results


def linux_mounts(path, text):
    """Return matching mount entries from outermost to innermost."""
    mounts = {}
    for line in text.splitlines():
        before, separator, after = line.partition(" - ")
        details = before.split()
        filesystem = after.split()
        if not separator or len(details) < 6 or len(filesystem) < 3:
            raise Unavailable
        location = re.sub(r"\\([0-7]{3})", lambda m: chr(int(m[1], 8)), details[4])
        if location != "/" and path != location and not path.startswith(f"{location}/"):
            continue
        if location in mounts or not re.fullmatch(r"[0-9]+:[0-9]+", details[2]):
            raise Unavailable
        mounts[location] = (details[2], filesystem[0], details[5].split(","))
    return dict(sorted(mounts.items(), key=lambda entry: len(entry[0])))


def local_nvme(major_minor):
    block = Path(f"/sys/dev/block/{major_minor}").resolve(strict=True)
    found = re.fullmatch(r"(nvme[0-9]+)n[0-9]+(?:p[0-9]+)?", block.name)
    if found is None or read_local(f"/sys/class/nvme/{found[1]}/transport").strip() != "pcie":
        raise Unavailable


def linux_docker_capacity(path):
    if not path.startswith("/") or path.startswith("//") or os.path.normpath(path) != path or path == "/":
        raise Unavailable
    mounts = linux_mounts(path, read_local("/proc/self/mountinfo"))
    if "/" not in mounts or any(fs not in {"ext4", "xfs", "btrfs"} for _, fs, _ in mounts.values()):
        raise Unavailable
    device, filesystem, options = next(reversed(mounts.values()))
    # Btrfs may span multiple block devices, which this probe does not verify.
    if filesystem not in {"ext4", "xfs"} or "rw" not in options:
        raise Unavailable
    local_nvme(device)

    # Open only existing directory components, without following symlinks. Use
    # the same final descriptor for backing-device identity and free space.
    flags = os.O_PATH | os.O_DIRECTORY | os.O_NOFOLLOW
    fd = os.open("/", flags)
    try:
        for part in Path(path).parts[1:]:
            child = os.open(part, flags, dir_fd=fd)
            os.close(fd)
            fd = child
        info = os.fstat(fd)
        if not stat.S_ISDIR(info.st_mode) or f"{os.major(info.st_dev)}:{os.minor(info.st_dev)}" != device:
            raise Unavailable
        return free_bytes(fd)
    finally:
        os.close(fd)


def probe_linux(evidence, docker_root):
    try:
        total, available = linux_memory(read_local("/proc/meminfo"))
        evidence.metrics["memory_total_bytes"] = total
        evidence.floor("memory_available_bytes", available, 4 * GIB)
    except (OSError, ValueError):
        evidence.holds.append("linux_memory_unavailable")
    try:
        pressure = linux_io(read_local("/proc/pressure/io"))
        evidence.ceiling("linux_io_some_avg10_percent", pressure["some"], 5)
        evidence.ceiling("linux_io_full_avg10_percent", pressure["full"], 1)
    except (OSError, ValueError):
        evidence.holds.append("linux_io_pressure_unavailable")
    if docker_root is None:
        evidence.holds.append("linux_docker_path_required")
    else:
        try:
            capacity = linux_docker_capacity(docker_root)
            evidence.metrics["linux_docker_path_scope"] = "operator_supplied_candidate"
            evidence.floor("linux_docker_free_bytes", capacity, 50 * GIB)
        except (OSError, ValueError, AttributeError, RuntimeError):
            evidence.holds.append("linux_docker_path_unverified")


def collect(system, machine, external_uuid=None, docker_root=None):
    evidence = Evidence()
    pending = PENDING_GATES.copy()
    if system == "Darwin" and machine == "arm64":
        host, targets = "mac", MAC_TARGETS
        probe_mac(evidence, external_uuid)
    elif system == "Linux" and machine in {"x86_64", "amd64"}:
        host, targets = "acer", ACER_TARGETS
        probe_linux(evidence, docker_root)
        pending.append("linux_docker_daemon_data_root_unverified")
    else:
        host, targets = None, []
        evidence.holds.append("unsupported_host_platform")
    return {
        "schema_version": 1,
        "scope": "inventory_only",
        "observed_at_utc": datetime.now(timezone.utc).isoformat(),
        "host_profile": host,
        "planned_targets": targets,
        "metrics": evidence.metrics,
        "resource_status": "hold" if evidence.holds else "within_probe_limits",
        "hold_reasons": evidence.holds + pending,
        "workload_authorized": False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mac-external-volume-uuid", help="expected mounted external volume UUID")
    parser.add_argument("--linux-docker-path", help="configured local Docker data path to inspect")
    args = parser.parse_args()
    result = collect(
        platform.system(), platform.machine(),
        external_uuid=args.mac_external_volume_uuid, docker_root=args.linux_docker_path,
    )
    print(json.dumps(result, sort_keys=True, allow_nan=False))


if __name__ == "__main__":
    main()
