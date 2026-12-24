# Revoke Mac local access independently of shortcut registration

## Why

The local synthetic Mac client previously subscribed to workspace power notifications only when built with Quick Access. A second event-loop handoff could delay native revocation while the window was busy. [Issue #28](https://github.com/deephatch/deephatch/issues/28) requires revocation on every system resume.

## What Changes

- Subscribe to workspace power events on the Mac local host with and without Quick Access.
- Apply system sleep and wake directly to the synchronized native owner upon receipt.
- Test revocation during sign-in and publication without changing the machine's power state.

## Capabilities

### New Capabilities

- `local-mac-power` covers native Mac local-host power handling and its test boundary.

## Impact

The Mac local host selects the already pinned nsworkspace dependency. No new package or lockfile is required. Shortcut registration remains optional. Default desktop behavior, renderer commands and clipboard policy stay unchanged.
