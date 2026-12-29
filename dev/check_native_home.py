"""Check one trusted local macOS candidate for this user's literal home directory."""

import os
from pathlib import Path
import stat
import sys


def contains_home(path, home):
    if not home.is_absolute() or home == home.parent:
        raise ValueError()
    marker = os.fsencode(home)
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK | os.O_CLOEXEC)
    with os.fdopen(fd, "rb") as binary:
        before = os.fstat(fd)
        if not stat.S_ISREG(before.st_mode) or before.st_size == 0:
            raise ValueError()
        tail = b""
        while block := binary.read(64 * 1024):
            chunk = tail + block
            if marker in chunk:
                return True
            tail = chunk[-(len(marker) - 1):]
        after = os.fstat(fd)
        if (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns):
            raise ValueError()
    return False


def main(args):
    if len(args) != 1 or sys.platform != "darwin":
        print("On macOS run python3 -B dev/check_native_home.py EXECUTABLE")
        return 2
    try:
        matched = contains_home(args[0], Path.home())
    except (OSError, ValueError, RuntimeError):
        print("Check unavailable. Supply a stable, readable, nonempty regular file and a valid home directory.")
        return 2
    if matched:
        print("Local home path detected. Review build path remapping before sharing.")
        return 1
    print("No literal local home path found in this file. Other paths and encodings remain unchecked.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
