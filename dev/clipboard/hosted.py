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
