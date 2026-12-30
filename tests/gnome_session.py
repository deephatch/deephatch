"""Run a hosted Linux probe in its own disposable GNOME home."""

import errno
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
import time


def mount_id(fd):
    # st_dev alone cannot distinguish bind mounts on the same filesystem.
    for line in Path(f"/proc/self/fdinfo/{fd}").read_text().splitlines():
        if line.startswith("mnt_id:"):
            return int(line.split()[1])
    raise OSError("Missing Linux mount identity")


def empty(fd, mount, relative=()):
    for name in os.listdir(fd):
        path = (*relative, name)
        # The document portal can outlive dbus-run-session. Only try rmdir,
        # never inspect or enumerate its mount, even during detach.
        if path == ("runtime", "doc"):
            os.rmdir(name, dir_fd=fd)
        elif stat.S_ISDIR(os.stat(name, dir_fd=fd, follow_symlinks=False).st_mode):
            child = os.open(name, os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=fd)
            try:
                if mount_id(child) != mount:
                    raise OSError(errno.EBUSY, "Nested mount")
                empty(child, mount, path)
            finally:
                os.close(child)
            os.rmdir(name, dir_fd=fd)
        else:
            os.unlink(name, dir_fd=fd)


def cleanup(home, fd):
    mount = mount_id(fd)
    for attempt in range(21):
        try:
            empty(fd, mount)
            if not os.path.samestat(os.fstat(fd), home.lstat()):
                raise OSError("Session path changed")
            home.rmdir()
            return
        except OSError as error:
            if attempt == 20 or error.errno not in (errno.EBUSY, errno.ENOTEMPTY, errno.ENOENT):
                raise
            time.sleep(0.25)


def main(command):
    home = Path(tempfile.mkdtemp())
    fd = os.open(home, os.O_DIRECTORY | os.O_NOFOLLOW)
    status = 1
    try:
        runtime = home / "runtime"
        runtime.mkdir(mode=0o700)
        env = dict(os.environ, HOME=str(home), XDG_RUNTIME_DIR=str(runtime))
        status = subprocess.run(command, env=env).returncode
    finally:
        try:
            cleanup(home, fd)
        except OSError:
            print("Could not remove private GNOME session.", file=sys.stderr)
            status = status or 1
        finally:
            os.close(fd)
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
