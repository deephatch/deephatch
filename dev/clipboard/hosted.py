"""Guard against accidental use on a developer machine."""

import os


def require(ok):
    if not ok:
        raise RuntimeError("Synthetic clipboard proof failed")


def check_runner(platform):
    expected = {
        "GITHUB_ACTIONS": "true",
        "GITHUB_REPOSITORY": "deephatch/deephatch",
        "DEEPHATCH_RUNNER_TYPE": "github-hosted",
        "RUNNER_OS": platform,
        "DEEPHATCH_CLIPBOARD_PROOF": "hosted-synthetic",
    }
    require(all(os.environ.get(key) == value for key, value in expected.items()))


def windows_text_formats():
    # Publish every standard text conversion eagerly, including the locale
    # Windows can otherwise add to CF_TEXT during CloseClipboard.
    text = "Synthetic DeepHatch fixture\0"
    return (
        (13, text.encode("utf-16-le")),  # CF_UNICODETEXT
        (16, (0x0409).to_bytes(4, "little")),  # CF_LOCALE (en-US)
        (1, text.encode("cp1252")),  # CF_TEXT
        (7, text.encode("cp437")),  # CF_OEMTEXT
    )


def verify_closed_write(current, after, window, owner):
    require(current and current == after and window and window == owner)
    return current


def check_virtual_x11():
    check_runner("Linux")
    require(os.environ.get("GDK_BACKEND") == "x11")
    require(os.environ.get("DISPLAY", "").startswith(":"))
    require("/xvfb-run." in os.environ.get("XAUTHORITY", ""))


WAYLAND_NAME = "wayland-deephatch"


def check_private_wayland():
    from pathlib import Path
    import stat

    check_runner("Linux")
    for key, value in {
        "GDK_BACKEND": "wayland", "XDG_SESSION_TYPE": "wayland",
        "XDG_CURRENT_DESKTOP": "GNOME", "GSETTINGS_BACKEND": "memory",
    }.items():
        require(os.environ.get(key) == value)
    require(not any(key in os.environ for key in ("DISPLAY", "XAUTHORITY", "WAYLAND_SOCKET")))
    require(os.environ.get("DBUS_SESSION_BUS_ADDRESS", "").startswith("unix:"))
    home = Path(os.environ.get("HOME", ""))
    runtime = home / "runtime"
    require(home.is_absolute() and os.environ.get("XDG_RUNTIME_DIR") == str(runtime))
    for directory in (home, runtime):
        info = directory.lstat()
        require(stat.S_ISDIR(info.st_mode) and info.st_uid == os.getuid())
        require(stat.S_IMODE(info.st_mode) == 0o700)
    return runtime / WAYLAND_NAME


def wayland_peer():
    import socket
    import struct

    path = check_private_wayland()
    if not path.is_socket():
        return None
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
        connection.settimeout(3)
        connection.connect(str(path))
        creds = connection.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize("iII"))
        pid, uid, _ = struct.unpack("iII", creds)
        require(uid == os.getuid())
        return pid


def await_write_gesture(window, controller, escape, request, wait_until):
    """Require a fresh focused key pair without retaining any key values."""
    events = []

    def record(pressed, key):
        events.append((pressed, key == escape and window.is_active()))
        return True

    controller.connect("key-pressed", lambda _, key, *args: record(True, key))
    controller.connect("key-released", lambda _, key, *args: record(False, key))
    window.add_controller(controller)
    try:
        require(window.is_active())
        request()
        wait_until(lambda: len(events) >= 2, "focused Wayland write gesture")
        require(events == [(True, True), (False, True)] and window.is_active())
    finally:
        window.remove_controller(controller)
