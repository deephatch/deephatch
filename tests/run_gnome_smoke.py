"""Exercise the locked preview or hosted synthetic clipboard probe inside an isolated GNOME Shell on Xvfb."""

import os
from pathlib import Path
import re
import runpy
import sys
import subprocess
import time

import run_desktop_smoke

CLIPBOARD = Path(__file__).resolve().parents[1] / "dev" / "clipboard"


def query(*args):
    result = subprocess.run(args, capture_output=True, text=True, timeout=5)
    return result.stdout.strip() if result.returncode == 0 else ""


def shell_version(pid):
    # Check the process on the private bus and the window manager on our display.
    bus = ("gdbus", "call", "--session", "--dest")
    owner = query(
        *bus, "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus",
        "--method", "org.freedesktop.DBus.GetConnectionUnixProcessID", "org.gnome.Shell",
    )
    if owner != f"(uint32 {pid},)":
        return None
    wm = query("xprop", "-root", "_NET_SUPPORTING_WM_CHECK")
    window = re.search(r"window id # (0x[0-9a-fA-F]+)$", wm)
    if not window or query("xprop", "-id", window[1], "_NET_WM_NAME").split(" = ")[-1] != '"GNOME Shell"':
        return None
    version = query(
        *bus, "org.gnome.Shell", "--object-path", "/org/gnome/Shell",
        "--method", "org.freedesktop.DBus.Properties.Get", "org.gnome.Shell", "ShellVersion",
    )
    return version or None


def verify(shell, *, clipboard=False):
    deadline = time.monotonic() + 45
    while shell.poll() is None:
        version = shell_version(shell.pid)
        if version:
            break
        if time.monotonic() >= deadline:
            raise SystemExit("GNOME Shell did not become ready on X11 and D-Bus.")
        time.sleep(0.5)
    else:
        raise SystemExit("GNOME Shell exited before startup completed.")
    print(f"GNOME Shell ready on X11, version {version}", flush=True)
    if clipboard:
        subprocess.run(
            [sys.executable, "-I", "-B", str(CLIPBOARD / "gtk_probe.py")],
            check=True, timeout=30,
        )
    else:
        run_desktop_smoke.main(["--offline"])
    if shell.poll() is not None or shell_version(shell.pid) != version:
        raise SystemExit("GNOME Shell was lost during the probe.")
    probe = "Synthetic GTK clipboard" if clipboard else "Locked WebKitGTK preview"
    print(f"{probe} passed under GNOME Shell on Xvfb.")


def main(args=()):
    clipboard = list(args) == ["--clipboard"]
    if args and not clipboard:
        raise SystemExit("Unknown GNOME probe.")
    if clipboard:
        guard = runpy.run_path(str(CLIPBOARD / "hosted.py"))
        guard["check_virtual_x11"]()
        home = os.environ.get("HOME")
        if not (home and os.environ.get("XDG_RUNTIME_DIR") == home + "/runtime"
                and os.environ.get("XDG_CURRENT_DESKTOP") == "GNOME"
                and os.environ.get("XDG_SESSION_TYPE") == "x11"
                and os.environ.get("GSETTINGS_BACKEND") == "memory"
                and "WAYLAND_DISPLAY" not in os.environ):
            raise SystemExit("Requires a private GNOME profile.")
    if os.environ.get("GITHUB_ACTIONS") != "true" or not all(
        os.environ.get(key) for key in ("DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR")
    ):
        raise SystemExit("Requires the isolated hosted X11 and D-Bus workflow.")
    with subprocess.Popen(["gnome-shell"]) as shell:
        try:
            verify(shell, clipboard=clipboard)
        finally:
            if shell.poll() is None:
                shell.terminate()
                try:
                    shell.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    shell.kill()


if __name__ == "__main__":
    main(sys.argv[1:])
