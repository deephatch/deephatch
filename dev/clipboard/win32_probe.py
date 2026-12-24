"""Hosted-only Windows ownership experiment. Never read clipboard data."""

import ctypes as c
from ctypes import wintypes as w
from pathlib import Path
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hosted import check_runner, require, verify_closed_write, windows_text_formats

check_runner("Windows")
require(sys.platform == "win32")
user = c.WinDLL("user32", use_last_error=True)
kernel = c.WinDLL("kernel32", use_last_error=True)


def bind(dll, name, result, *arguments):
    fn = getattr(dll, name)
    fn.restype = result
    fn.argtypes = arguments
    return fn


create = bind(user, "CreateWindowExW", w.HWND, w.DWORD, w.LPCWSTR, w.LPCWSTR,
              w.DWORD, c.c_int, c.c_int, c.c_int, c.c_int, w.HWND, w.HMENU,
              w.HINSTANCE, w.LPVOID)
destroy = bind(user, "DestroyWindow", w.BOOL, w.HWND)
peek = bind(user, "PeekMessageW", w.BOOL, c.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT)
open_board = bind(user, "OpenClipboard", w.BOOL, w.HWND)
close = bind(user, "CloseClipboard", w.BOOL)
owner = bind(user, "GetClipboardOwner", w.HWND)
holder = bind(user, "GetOpenClipboardWindow", w.HWND)
sequence = bind(user, "GetClipboardSequenceNumber", w.DWORD)
count = bind(user, "CountClipboardFormats", c.c_int)
empty = bind(user, "EmptyClipboard", w.BOOL)
register = bind(user, "RegisterClipboardFormatW", w.UINT, w.LPCWSTR)
present = bind(user, "IsClipboardFormatAvailable", w.BOOL, w.UINT)
publish = bind(user, "SetClipboardData", w.HANDLE, w.UINT, w.HANDLE)
allocate = bind(kernel, "GlobalAlloc", w.HANDLE, w.UINT, c.c_size_t)
lock = bind(kernel, "GlobalLock", w.LPVOID, w.HANDLE)
unlock = bind(kernel, "GlobalUnlock", w.BOOL, w.HANDLE)
free = bind(kernel, "GlobalFree", w.HANDLE)

# A message-only HWND supplies a non-null clipboard owner. No delayed formats.
window = create(0, "STATIC", "DeepHatch fixture", 0, 0, 0, 0, 0, -3, None, None, None)
require(window)
formats = [
    (register("ExcludeClipboardContentFromMonitorProcessing"), bytes(4)),
    (register("CanIncludeInClipboardHistory"), bytes(4)),
    (register("CanUploadToCloudClipboard"), bytes(4)),
    *windows_text_formats(),
]
require(all(fmt for fmt, _ in formats))


def send(fmt, data):
    handle = allocate(2, len(data))  # GMEM_MOVEABLE
    require(handle)
    try:
        address = lock(handle)
        require(address)
        c.memmove(address, data, len(data))
        c.set_last_error(0)
        require(not unlock(handle) and c.get_last_error() == 0)
        require(publish(fmt, handle))
        handle = None  # ownership transferred to Windows
    finally:
        if handle:
            free(handle)


def require_empty():
    c.set_last_error(0)
    require(count() == 0 and c.get_last_error() == 0)


def write(expected, source):
    require(open_board(window))
    try:
        if expected:
            require(source and sequence() == expected and owner() == source)
        else:
            require_empty()
            # EmptyClipboard leaves our own HWND as owner after a test clear.
            require(owner() == source)
        require(empty())
        for fmt, data in formats:
            send(fmt, data)
        current = sequence()
        require(current and current != expected and owner() == window)
        require(all(present(fmt) for fmt, _ in formats))
    finally:
        require(close())
    return verify_closed_write(current, sequence(), window, owner())


def child(*args):
    return subprocess.Popen(
        [sys.executable, "-I", "-B", __file__, *map(str, args)],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
    )


def finish(other):
    other.stdin.close()
    require(other.wait(timeout=10) == 0)
    other.stdout.close()


def clear(expected):
    if not expected or not open_board(window):
        return "busy"
    try:
        if sequence() != expected or owner() != window:
            return "changed"
        # Force an independent process to try opening between check and
        # clear. It must see our HWND holding the clipboard and be excluded.
        contender = child("contend", window)
        finish(contender)
        require(holder() == window and owner() == window and sequence() == expected)
        require(empty())
        require_empty()
        return "cleared"
    finally:
        require(close())


def replace(expected):
    writer = child("external", expected, window)
    # The previous owner can receive synchronous WM_DESTROYCLIPBOARD.
    # Process sent messages while the competing process takes ownership.
    deadline = time.monotonic() + 10
    while writer.poll() is None:
        require(time.monotonic() < deadline)
        peek(c.byref(w.MSG()), None, 0, 0, 0)
        time.sleep(0.01)
    finish(writer)
    changed = sequence()
    require(changed and changed != expected and owner() != window)
    require(all(present(fmt) for fmt, _ in formats))
    return changed


def worker():
    other = None
    changed = None
    source = None
    for line in sys.stdin:
        command, *args = line.split()
        if command == "write":
            result = write(int(args[0]), source)
            source = window
        elif command == "clear":
            result = clear(int(args[0]))
        elif command == "hold":
            other = child("hold-open")
            require(other.stdout.readline().strip() == "ready")
            require(holder() and holder() != window)
            result = "holding"
        elif command == "release":
            finish(other)
            result = "released"
        elif command == "replace":
            changed = replace(int(args[0]))
            result = "replaced"
        elif command == "verify-replacement":
            require(changed and sequence() == changed and owner() != window)
            require(all(present(fmt) for fmt, _ in formats))
            result = "intact"
        else:
            raise RuntimeError("Unknown probe operation")
        print(result, flush=True)


try:
    mode = sys.argv[1:]
    if not mode:
        worker()
    elif mode[0] == "external":
        write(int(mode[1]), int(mode[2]))
    elif mode[0] == "contend":
        require(holder() == int(mode[1]))
        require(not open_board(window))
    elif mode == ["hold-open"]:
        require(open_board(window))
        try:
            print("ready", flush=True)
            sys.stdin.read()
        finally:
            require(close())
    else:
        raise RuntimeError("Unknown probe role")
finally:
    require(destroy(window))
