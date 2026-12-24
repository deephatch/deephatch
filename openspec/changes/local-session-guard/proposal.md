## Why

A foreground development vault can stay open indefinitely when no input arrives. A delayed login can also finish after the user has left the app. Issue #28 tracks OS lifecycle evidence.

## What Changes

- Enforce a native five-minute idle deadline and a 30-second sign-in deadline in the opt-in synthetic local client.
- Check app activation on Mac alongside the existing window focus policy. Disclose the timeout on the unlock screen and announce expiry.
- Exercise the timer in the live smoke harness with a short deadline.

## Capabilities

### New Capabilities

- `local-session-guard` governs deadlines and revocation in the local client.

## Impact

The existing pinned Objective-C bindings are optional direct dependencies on Mac. The default desktop, offline sample, fixture, system settings and clipboard remain unchanged.
