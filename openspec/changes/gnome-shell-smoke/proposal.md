## Why

Issue #5 requires WebView evidence on the target desktops. The existing bare X11 check cannot show whether the preview works under GNOME Shell.

## What Changes

Run the same locked preview smoke on Ubuntu with GNOME Shell managing a private X11 display. Preserve the existing virtual display and Windows checks.

## Capabilities

### New Capabilities

- desktop-preview gains a GNOME Shell runtime check.

## Impact

The hosted Ubuntu desktop job installs additional distribution packages. Application builds and runtime permissions are unchanged.
