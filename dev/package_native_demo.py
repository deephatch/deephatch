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


class PackageError(ValueError):
    """Only fixed validation messages may be displayed to the operator."""


class PackageParser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Invalid arguments. Supply --binary and --destination. See --help.\n")


def validate_binary(binary, *, live=False):
    info = os.fstat(binary.fileno())
    if not stat.S_ISREG(info.st_mode) or not info.st_mode & stat.S_IXUSR or info.st_size < 16:
        raise PackageError("Supply an existing executable file from the native-demo build")

    cpu = {"arm64": 0x0100000C, "x86_64": 0x01000007}.get(platform.machine())
    with mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as contents:
        magic, architecture, _, file_type = struct.unpack_from("<IIII", contents)
        if (magic, architecture, file_type) != (0xFEEDFACF, cpu, 2):
            raise PackageError("The source must be a native Mach-O executable for this Mac")
        if any(
            contents.find(marker) >= 0 for marker in
            (b"demo-smoke-focus-lost", b"DeepHatch native demo smoke:", b"local-smoke-request")
        ):
            raise PackageError("A native-demo-smoke binary cannot be packaged")
        if (contents.find(LIVE_ID.encode("ascii")) >= 0) != live:
            raise PackageError("Use --live only with the separate local Vaultwarden executable")
        if any(
            contents.find(marker) < 0 for marker in
            ((LIVE_ID if live else BUNDLE_ID).encode("ascii"), b"Native demo command denied", b"demo_unlock")
        ):
            raise PackageError("The binary does not contain the ordinary native-demo markers")


def bundle_destination(path):
    destination = path.parent.resolve() / path.name
    targets = (ROOT / "target", ROOT / "src-tauri" / "target")
    if destination.suffix != ".app" or not any(destination.parent.is_relative_to(root) for root in targets):
        raise PackageError("Choose a new .app destination under this checkout's target directory")
    return destination


def ensure_local_signature(destination):
    verify = [CODESIGN, "--verify", "--strict", str(destination)]
    if subprocess.run(verify, capture_output=True).returncode != 0:
        subprocess.run(
            [CODESIGN, "--force", "--sign", "-", "--timestamp=none", str(destination)],
            check=True, capture_output=True,
        )
        subprocess.run(verify, check=True, capture_output=True)


def package(binary_path, destination, *, live=False):
    if sys.platform != "darwin":
        raise PackageError("This local app wrapper requires macOS")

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
    parser = PackageParser(prog="package_native_demo.py", description=__doc__)
    parser.add_argument("--binary", required=True, type=Path, help="trusted, already-built ordinary native demo")
    parser.add_argument("--destination", required=True, type=Path, help="new path under target, ending in .app")
    parser.add_argument("--live", action="store_true", help="package the local Vaultwarden development build")
    args = parser.parse_args()
    try:
        package(args.binary, args.destination, live=args.live)
    except FileExistsError:
        parser.exit(1, "Destination already exists. Choose a new .app path.\n")
    except PackageError as error:
        parser.exit(1, f"{error}.\n")
    except subprocess.SubprocessError:
        parser.exit(1, "Local signature check failed. Check codesign and retry with a new destination.\n")
    except OSError:
        parser.exit(1, "Check file permissions, available space and access to codesign.\n")
    except (ValueError, RuntimeError):
        parser.exit(1, "Check the binary and destination paths for invalid values or symbolic links.\n")
    except Exception:
        # Unexpected tracebacks also contain workstation paths. Keep the CLI quiet.
        parser.exit(1, "Unexpected packaging failure. Check the local build and destination before retrying.\n")
    print("Private app bundle created at the requested destination.")


if __name__ == "__main__":
    main()
