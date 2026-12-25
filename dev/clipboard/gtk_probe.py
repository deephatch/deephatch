"""GTK4 on a hosted virtual display. Observe replacement, never clear."""

import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hosted import WAYLAND_NAME, await_write_gesture, check_virtual_x11, require, wayland_peer

wayland = os.environ.get("GDK_BACKEND") == "wayland"
if wayland:
    require(os.environ.get("WAYLAND_DISPLAY") == WAYLAND_NAME)
    require(wayland_peer() == int(os.environ["DEEPHATCH_SHELL_PID"]))
else:
    check_virtual_x11()
require(sys.platform == "linux")

import gi
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk

Gtk.init()
display = Gdk.Display.get_default()
if wayland:
    require(display.__gtype__.name == "GdkWaylandDisplay" and display.get_name() == WAYLAND_NAME)
board = display.get_clipboard()
hint = "application/x-kde-passwordManagerHint"
text = "text/plain;charset=utf-8"
provider = Gdk.ContentProvider.new_union([
    Gdk.ContentProvider.new_for_bytes(text, GLib.Bytes.new(b"Synthetic DeepHatch fixture")),
    Gdk.ContentProvider.new_for_bytes(hint, GLib.Bytes.new(b"secret")),
])


def has_fixture_formats():
    formats = board.get_formats()
    return all(formats.contain_mime_type(mime) for mime in (hint, text))


def wait_until(condition, stage):
    deadline = time.monotonic() + 8
    while not condition():
        if time.monotonic() >= deadline:
            raise RuntimeError("Timed out during " + stage)
        GLib.MainContext.default().iteration(False)
        time.sleep(0.005)


replacement = sys.argv[1:] == ["replacement"]
require(replacement or len(sys.argv) == 1)
if wayland:
    # Wayland delivers selection offers to the keyboard-focused client.
    seat = display.get_default_seat()
    wait_until(lambda: seat is not None and seat.get_keyboard() is not None, "Wayland keyboard availability")
    role = "replacement" if replacement else "initial"
    print("Wayland keyboard available for", role, file=sys.stderr, flush=True)
    window = Gtk.Window(title="Synthetic clipboard probe")
    window.set_default_size(320, 180)
    window.set_child(Gtk.Button(label="Synthetic probe"))
    window.present()
    wait_until(window.is_active, role + " Wayland window activation")
    if replacement:
        wait_until(lambda: not board.is_local() and has_fixture_formats(), "first remote offer")

    # A focused surface alone need not have received an input serial.
    # Require a new key pair on each writer before changing the selection.
    def request_gesture():
        sys.stdout.buffer.write(b"R\n" if replacement else b"I")
        sys.stdout.buffer.flush()

    controller = Gtk.EventControllerKey.new()
    controller.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
    await_write_gesture(window, controller, Gdk.KEY_Escape, request_gesture, wait_until)
    print("Wayland write gesture verified for", role, file=sys.stderr, flush=True)
    if replacement:
        require(not board.is_local() and has_fixture_formats())

require(board.set_content(provider))
display.sync()
require(board.is_local() and has_fixture_formats())

if replacement:
    if wayland:
        # Keep this surface mapped and its owner alive through focus transfer.
        require(window.is_active())
    # Serve format requests from the observer until it closes the pipe.
    loop = GLib.MainLoop()

    def stop(*_):
        loop.quit()
        return False

    GLib.io_add_watch(sys.stdin, GLib.PRIORITY_DEFAULT, GLib.IO_HUP | GLib.IO_IN, stop)
    GLib.timeout_add_seconds(30 if wayland else 15, stop)
    print("owned", flush=True)
    loop.run()
    if wayland:
        wait_until(lambda: not window.is_active(), "replacement focus departure")
        require(board.is_local() and has_fixture_formats())
else:
    with subprocess.Popen(
        [sys.executable, "-I", "-B", __file__, "replacement"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    ) as other:
        if wayland:
            require(other.stdout.readline() == "R\n" and other.poll() is None)
            sys.stdout.buffer.write(b"R")
            sys.stdout.buffer.flush()
        require(other.stdout.readline().strip() == "owned")

        if wayland:
            # Drain pending focus loss and source cancellation before another
            # selection offer can arrive. Both windows remain mapped.
            wait_until(lambda: not window.is_active(), "initial focus departure")
            wait_until(lambda: not board.is_local(), "initial source cancellation")
            require(other.poll() is None)
            sys.stdout.buffer.write(b"F")
            sys.stdout.buffer.flush()
            wait_until(window.is_active, "initial focus return")

        def observed():
            require(other.poll() is None)
            return (not wayland or window.is_active()) and not board.is_local() and has_fixture_formats()

        wait_until(observed, "replacement offer")
        other.stdin.close()
        require(other.wait(timeout=5) == 0)
    print("PASS: GTK4", display.__gtype__.name, "observed identical replacement and advisory format")
