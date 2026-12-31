"""Exercise the locked preview, fictional archive or hosted synthetic clipboard probe inside an isolated GNOME Shell on Xvfb or headless Wayland."""

from contextlib import contextmanager
import os
from pathlib import Path
import re
import runpy
import select
import sys
import subprocess
import time

import run_desktop_smoke

CLIPBOARD = Path(__file__).resolve().parents[1] / "dev" / "clipboard"


def query(*args):
    result = subprocess.run(args, capture_output=True, text=True, timeout=5)
    return result.stdout.strip() if result.returncode == 0 else ""


def wayland_peer():
    return runpy.run_path(str(CLIPBOARD / "hosted.py"))["wayland_peer"]()


def shell_version(pid, *, wayland=False):
    # Check the process on the private bus and the window manager on our display.
    bus = ("gdbus", "call", "--session", "--dest")
    owner = query(
        *bus, "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus",
        "--method", "org.freedesktop.DBus.GetConnectionUnixProcessID", "org.gnome.Shell",
    )
    if owner != f"(uint32 {pid},)":
        return None
    if wayland:
        if wayland_peer() != pid:
            return None
    else:
        wm = query("xprop", "-root", "_NET_SUPPORTING_WM_CHECK")
        window = re.search(r"window id # (0x[0-9a-fA-F]+)$", wm)
        if not window or query("xprop", "-id", window[1], "_NET_WM_NAME").split(" = ")[-1] != '"GNOME Shell"':
            return None
    version = query(
        *bus, "org.gnome.Shell", "--object-path", "/org/gnome/Shell",
        "--method", "org.freedesktop.DBus.Properties.Get", "org.gnome.Shell", "ShellVersion",
    )
    return version or None


@contextmanager
def keyboard_session(pid, call):
    # Pin all requests to the unique bus connection of the launched Shell.
    dbus = ("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")
    service = "org.gnome.Mutter.RemoteDesktop"
    owner, = call(*dbus, "GetNameOwner", "(s)", (service,))
    actual, = call(*dbus, "GetConnectionUnixProcessID", "(s)", (owner,))
    if not owner.startswith(":") or actual != pid:
        raise SystemExit("Unexpected virtual keyboard service owner.")
    path, = call(owner, "/org/gnome/Mutter/RemoteDesktop", service, "CreateSession")
    session = (owner, path, service + ".Session")
    try:
        call(*session, "Start")
        # Shell owns its bus name before the startup animation completes.
        # Escape creates the virtual seat keyboard and leaves the overview.
        time.sleep(2)
        for pressed in (True, False):
            call(*session, "NotifyKeyboardKeycode", "(ub)", (1, pressed))
        time.sleep(0.5)

        def verify_owner():
            current, = call(*dbus, "GetConnectionUnixProcessID", "(s)", (owner,))
            if current != pid:
                raise SystemExit("Changed virtual keyboard service owner.")

        def write_gesture():
            verify_owner()
            for pressed in (True, False):
                call(*session, "NotifyKeyboardKeycode", "(ub)", (1, pressed))

        def cycle_windows():
            verify_owner()
            # GNOME cycle-windows, Alt+Escape. Never accept arbitrary input.
            for code, pressed in ((56, True), (1, True), (1, False), (56, False)):
                call(*session, "NotifyKeyboardKeycode", "(ub)", (code, pressed))

        yield write_gesture, cycle_windows
    finally:
        call(*session, "Stop")


def private_keyboard(shell):
    if shell.poll() is not None or wayland_peer() != shell.pid:
        raise SystemExit("Lost private compositor before keyboard setup.")
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

    def call(owner, path, interface, method, signature=None, values=()):
        params = GLib.Variant(signature, values) if signature else None
        return bus.call_sync(
            owner, path, interface, method, params, None,
            Gio.DBusCallFlags.NO_AUTO_START, 5000, None,
        ).unpack()

    return keyboard_session(shell.pid, call)


def wayland_probe(shell, command, version):
    env = dict(os.environ, WAYLAND_DISPLAY="wayland-deephatch",
               DEEPHATCH_SHELL_PID=str(shell.pid))
    with private_keyboard(shell) as (gesture, cycle), subprocess.Popen(
        command, stdout=subprocess.PIPE, env=env,
    ) as probe:
        try:
            # One fixed key pair per focused writer. The final focus cycle
            # still requires cancellation of the first writer's source.
            deadline = time.monotonic() + 25
            for marker, action in ((b"I", gesture), (b"R", gesture), (b"F", cycle)):
                remaining = deadline - time.monotonic()
                if (remaining <= 0 or not select.select([probe.stdout], [], [], remaining)[0]
                        or probe.stdout.read(1) != marker):
                    raise SystemExit("Missing verified Wayland keyboard request.")
                if (probe.poll() is not None or shell.poll() is not None
                        or shell_version(shell.pid, wayland=True) != version):
                    raise SystemExit("Lost private compositor or probe before keyboard input.")
                action()
            if probe.wait(timeout=15) != 0:
                raise SystemExit("Wayland replacement verification failed.")
            print("GTK Wayland focus return and replacement offer verified.")
        finally:
            if probe.poll() is None:
                probe.kill()


def close_overview(shell, version):
    # Only address the unique bus connection of the launched private Shell.
    if shell.poll() is not None or shell_version(shell.pid) != version:
        raise SystemExit("Lost private Shell before archive launch.")
    bus = ("gdbus", "call", "--session", "--dest")
    daemon = (*bus, "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus", "--method")
    owner = re.fullmatch(r"\('(:[0-9]+\.[0-9]+)',\)", query(
        *daemon, "org.freedesktop.DBus.GetNameOwner", "org.gnome.Shell",
    ))
    if not owner or query(*daemon, "org.freedesktop.DBus.GetConnectionUnixProcessID", owner[1]) != (
        f"(uint32 {shell.pid},)"
    ):
        raise SystemExit("Unexpected private Shell owner.")
    target = (*bus, owner[1], "--object-path", "/org/gnome/Shell", "--method")
    key = ("org.gnome.Shell", "OverviewActive")
    read = (*target, "org.freedesktop.DBus.Properties.Get", *key)
    active = query(*read)
    if active == "(<true>,)":
        if shell.poll() is not None or query(
            *target, "org.freedesktop.DBus.Properties.Set", *key, "<false>",
        ) != "()":
            raise SystemExit("Could not dismiss private GNOME Overview.")
        deadline = time.monotonic() + 5
        while active == "(<true>,)" and time.monotonic() < deadline:
            time.sleep(0.1)
            active = query(*read)
    if active != "(<false>,)" or shell.poll() is not None or shell_version(shell.pid) != version:
        raise SystemExit("Private GNOME Overview did not close on the expected Shell.")
    print("Private GNOME Overview confirmed inactive.", flush=True)


def archive_failure(output):
    # Match complete native failure lines. Never forward arbitrary child text.
    stages = (
        "initial focus", "webview focus request", "script initialization", "required DOM",
        "document focus", "IPC listeners", "unlock disabled", "initial lock", "unlock",
        "unlock focus", "unlock results", "search", "filter", "reveal", "structured",
        "create", "copy", "delete", "import", "receipt", "otp", "lock", "stale unlock",
        "stale preview", "stale select", "stale lock", "stale access", "stale reopen",
        "focus transition", "focus loss", "native focus loss", "unexpected blur",
        "unexpected lock", "edit begin", "edit cancel", "edit draft", "edit focus",
        "edit generator", "edit refresh", "edit reveal", "edit save", "idle reopen", "timeout",
    )
    lines = output.splitlines()
    for stage in stages:
        if f"DeepHatch native demo smoke: FAIL ({stage})".encode() in lines:
            return stage
    return "unrecognized result"


def archive_probe(shell, version):
    manifest = run_desktop_smoke.MANIFEST.parent / "sample-import" / "Cargo.toml"
    binary = "deephatch-sample-import"
    feature = "sample-import-smoke"
    build = subprocess.run([
        "cargo", "build", "--manifest-path", str(manifest), "--locked", "--offline",
        "--features", feature, "--bin", binary, "--message-format=json-render-diagnostics",
    ], check=True, stdout=subprocess.PIPE, encoding="utf-8", timeout=150)
    executable = run_desktop_smoke.smoke_executable(
        build.stdout, manifest, binary=binary, feature=feature,
    )
    close_overview(shell, version)
    # Only the three fixed native lines are evidence. Never echo WebView output.
    result = subprocess.run([executable], capture_output=True, timeout=30)
    if result.returncode or result.stdout != (
        b"DeepHatch native demo smoke: archive verified\nDeepHatch native demo smoke: login verified\nDeepHatch native demo smoke: PASS\n"
    ):
        raise SystemExit(f"Missing exact fictional archive and focus-loss evidence. "
                         f"Stage: {archive_failure(result.stdout)}. Exit: {result.returncode}.")


def verify(shell, *, clipboard=False, wayland=False, archive=False):
    backend = "headless Wayland" if wayland else "X11"
    deadline = time.monotonic() + 45
    while shell.poll() is None:
        version = shell_version(shell.pid, wayland=wayland)
        if version:
            break
        if time.monotonic() >= deadline:
            raise SystemExit(f"GNOME Shell did not become ready on {backend} and D-Bus.")
        time.sleep(0.5)
    else:
        raise SystemExit("GNOME Shell exited before startup completed.")
    print(f"GNOME Shell ready on {backend}, version {version}", flush=True)
    if archive:
        archive_probe(shell, version)
    elif clipboard:
        command = [sys.executable, "-I", "-B", str(CLIPBOARD / "gtk_probe.py")]
        if wayland:
            wayland_probe(shell, command, version)
        else:
            subprocess.run(command, check=True, timeout=30)
    else:
        run_desktop_smoke.main(["--offline"])
    if shell.poll() is not None or shell_version(shell.pid, wayland=wayland) != version:
        raise SystemExit("GNOME Shell was lost during the probe.")
    probe = "Synthetic GTK clipboard" if clipboard else "Locked WebKitGTK preview"
    if archive:
        probe = "Fictional archive readback and focus loss"
    print(f"{probe} passed under GNOME Shell on {backend}.")


def main(args=()):
    wayland = list(args) == ["--clipboard-wayland"]
    clipboard = wayland or list(args) == ["--clipboard"]
    archive = list(args) == ["--archive"]
    if args and not (clipboard or archive):
        raise SystemExit("Unknown GNOME probe.")
    command = ["gnome-shell"]
    if wayland:
        guard = runpy.run_path(str(CLIPBOARD / "hosted.py"))
        path = guard["check_private_wayland"]()
        if "WAYLAND_DISPLAY" in os.environ or path.exists() or path.is_symlink():
            raise SystemExit("Requires an unused private Wayland display.")
        command.extend(["--headless", "--wayland", "--no-x11", "--virtual-monitor", "1280x800",
                        "--wayland-display", path.name])
    elif clipboard or archive:
        if clipboard:
            guard = runpy.run_path(str(CLIPBOARD / "hosted.py"))
            guard["check_virtual_x11"]()
        elif not (os.environ.get("RUNNER_OS") == "Linux"
                  and os.environ.get("DEEPHATCH_RUNNER_TYPE") == "github-hosted"
                  and os.environ.get("GDK_BACKEND") == "x11"
                  and re.fullmatch(r":[0-9]+", os.environ.get("DISPLAY", ""))
                  and "/xvfb-run." in os.environ.get("XAUTHORITY", "")
                  and os.environ.get("DBUS_SESSION_BUS_ADDRESS", "").startswith("unix:")):
            raise SystemExit("Requires hosted Xvfb and private D-Bus.")
        home = os.environ.get("HOME")
        if not (home and os.environ.get("XDG_RUNTIME_DIR") == home + "/runtime"
                and os.environ.get("XDG_CURRENT_DESKTOP") == "GNOME"
                and os.environ.get("XDG_SESSION_TYPE") == "x11"
                and os.environ.get("GSETTINGS_BACKEND") == "memory"
                and "WAYLAND_DISPLAY" not in os.environ):
            raise SystemExit("Requires a private GNOME profile.")
    if not wayland and (os.environ.get("GITHUB_ACTIONS") != "true" or not all(
        os.environ.get(key) for key in ("DISPLAY", "DBUS_SESSION_BUS_ADDRESS", "XDG_RUNTIME_DIR")
    )):
        raise SystemExit("Requires the isolated hosted X11 and D-Bus workflow.")
    with subprocess.Popen(command) as shell:
        try:
            verify(shell, clipboard=clipboard, wayland=wayland, archive=archive)
        finally:
            if shell.poll() is None:
                shell.terminate()
                try:
                    shell.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    shell.kill()


if __name__ == "__main__":
    main(sys.argv[1:])
