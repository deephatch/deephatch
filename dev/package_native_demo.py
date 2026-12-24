"""Wrap an existing local native-demo binary in a private macOS app bundle."""

import argparse
import mmap
import os
import platform
import plistlib
import shutil
import stat
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUNDLE_ID = "org.deephatch.native-demo"
BUNDLE_NAME = "DeepHatch Native Demo"
LIVE_ID = "org.deephatch.native-live"
LIVE_NAME = "DeepHatch Local Vault"
EXECUTABLE = "deephatch-desktop"
CODESIGN = "/usr/bin/codesign"


def validate_binary(binary, *, live=False):
    info = os.fstat(binary.fileno())
    if not stat.S_ISREG(info.st_mode) or not info.st_mode & stat.S_IXUSR or info.st_size < 16:
        raise ValueError("Supply an existing executable file from the native-demo build")

    cpu = {"arm64": 0x0100000C, "x86_64": 0x01000007}.get(platform.machine())
    with mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as contents:
        magic, architecture, _, file_type = struct.unpack_from("<IIII", contents)
        if (magic, architecture, file_type) != (0xFEEDFACF, cpu, 2):
            raise ValueError("The source must be a native Mach-O executable for this Mac")
        if any(
            contents.find(marker) >= 0 for marker in
            (b"demo-smoke-focus-lost", b"DeepHatch native demo smoke:", b"local-smoke-request")
        ):
            raise ValueError("A native-demo-smoke binary cannot be packaged")
        if (contents.find(LIVE_ID.encode("ascii")) >= 0) != live:
            raise ValueError("Use --live only with the separate local Vaultwarden executable")
        if any(
            contents.find(marker) < 0 for marker in
            ((LIVE_ID if live else BUNDLE_ID).encode("ascii"), b"Native demo command denied", b"demo_unlock")
        ):
            raise ValueError("The binary does not contain the ordinary native-demo markers")


def bundle_destination(path):
    destination = path.parent.resolve() / path.name
    targets = (ROOT / "target", ROOT / "src-tauri" / "target")
    if destination.suffix != ".app" or not any(destination.parent.is_relative_to(root) for root in targets):
        raise ValueError("Choose a new .app destination under this checkout's target directory")
    return destination


def ensure_local_signature(destination):
    verify = [CODESIGN, "--verify", "--strict", str(destination)]
    if subprocess.run(verify, capture_output=True).returncode != 0:
        subprocess.run(
            [CODESIGN, "--force", "--sign", "-", "--timestamp=none", str(destination)],
            check=True,
        )
        subprocess.run(verify, check=True)


def package(binary_path, destination, *, live=False):
    if sys.platform != "darwin":
        raise ValueError("This local app wrapper requires macOS")

    destination = bundle_destination(destination)
    fd = os.open(binary_path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
    with os.fdopen(fd, "rb") as binary:
        validate_binary(binary, live=live)
        name = LIVE_NAME if live else BUNDLE_NAME
        destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        destination.mkdir(mode=0o700)
        try:
            contents = destination / "Contents"
            executable = contents / "MacOS" / EXECUTABLE
            executable.parent.mkdir(parents=True)
            with executable.open("xb") as output:
                shutil.copyfileobj(binary, output)
            executable.chmod(0o700)
            with (contents / "Info.plist").open("xb") as info:
                plistlib.dump(
                    {
                        "CFBundleDisplayName": name,
                        "CFBundleExecutable": EXECUTABLE,
                        "CFBundleIdentifier": LIVE_ID if live else BUNDLE_ID,
                        "CFBundleInfoDictionaryVersion": "6.0",
                        "CFBundleName": name,
                        "CFBundlePackageType": "APPL",
                        "CFBundleShortVersionString": "0.0.0",
                        "CFBundleVersion": "1",
                    },
                    info,
                )
            ensure_local_signature(destination)
        except BaseException:
            shutil.rmtree(destination)
            raise
    return destination


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path, help="trusted, already-built ordinary native demo")
    parser.add_argument("--destination", required=True, type=Path, help="new path under target, ending in .app")
    parser.add_argument("--live", action="store_true", help="package the local Vaultwarden development build")
    args = parser.parse_args()
    try:
        destination = package(args.binary, args.destination, live=args.live)
    except FileExistsError:
        parser.exit(1, "Destination already exists. Choose a new .app path.\n")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Could not create the app: {error}\n")
    print(destination)


if __name__ == "__main__":
    main()
