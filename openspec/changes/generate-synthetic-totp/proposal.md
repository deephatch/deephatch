# Generate a synthetic Login code

## Why

[Issue #67](https://github.com/deephatch/deephatch/issues/67) needs a native source of temporary example codes without user credentials, seed input or a custom cryptographic implementation.

## What Changes

- Add an isolated, explicitly enabled SDK adapter for one fixed public TOTP example.
- Return only six digits and an exclusive UTC expiry to the native caller.
- Test published vectors, time limits, rollover and clock changes offline.

## Capabilities

### New Capabilities

- `synthetic-totp` defines the native code source for an optional sample Login.

## Impact

A separate manifest and lockfile keep the default desktop, existing sample and live dependency graphs unchanged. The enabled adapter retains the existing chrono advisory. No waiver or distribution approval is introduced.
