## Why

The Linux sample lacks a current-session lock signal independent of window focus. A resume can need revocation even when the client missed the suspend.

## What Changes

- Add an opt-in GNOME logind observer for the synthetic demo under #28.
- Add a separate opt-in for the synthetic loopback client. Keep the locked shell, ordinary local build and existing focus handling unchanged.
- Exercise decoding, admission and revocation in Linux CI without accessing a real desktop.

## Impact

The desktop adds an optional direct edge to the existing Linux GIO dependency. No new package, background service, IPC command or additional system permission is required.
