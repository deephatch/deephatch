"""GTK4 on a hosted virtual X11 display. Observe replacement, never clear."""

import os
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hosted import check_runner, require

check_runner("Linux")
require(sys.platform == "linux" and os.environ.get("GDK_BACKEND") == "x11")
require(os.environ["DISPLAY"].startswith(":"))
require("/xvfb-run." in os.environ["XAUTHORITY"])

import gi
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, GLib, Gtk

Gtk.init()
display = Gdk.Display.get_default()
board = display.get_clipboard()
hint = "application/x-kde-passwordManagerHint"
text = "text/plain;charset=utf-8"
provider = Gdk.ContentProvider.new_union([
    Gdk.ContentProvider.new_for_bytes(text, GLib.Bytes.new(b"Synthetic DeepHatch fixture")),
    Gdk.ContentProvider.new_for_bytes(hint, GLib.Bytes.new(b"secret")),
])
require(board.set_content(provider))
display.sync()
require(board.is_local() and board.get_formats().contain_mime_type(hint))

if sys.argv[1:] == ["replacement"]:
    # Serve format requests from the observer until it closes the pipe.
    loop = GLib.MainLoop()

    def stop(*_):
        loop.quit()
        return False

    GLib.io_add_watch(sys.stdin, GLib.PRIORITY_DEFAULT, GLib.IO_HUP | GLib.IO_IN, stop)
    GLib.timeout_add_seconds(15, stop)
    print("owned", flush=True)
    loop.run()
else:
    require(len(sys.argv) == 1)
    with subprocess.Popen(
        [sys.executable, "-I", "-B", __file__, "replacement"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    ) as other:
        require(other.stdout.readline().strip() == "owned")
        deadline = time.monotonic() + 8
        while board.is_local() or not board.get_formats().contain_mime_type(hint):
            require(other.poll() is None and time.monotonic() < deadline)
            GLib.MainContext.default().iteration(False)
            time.sleep(0.01)
        require(other.poll() is None)
        other.stdin.close()
        require(other.wait(timeout=5) == 0)
    print("PASS: GTK4 X11 observed identical replacement and advisory format")
