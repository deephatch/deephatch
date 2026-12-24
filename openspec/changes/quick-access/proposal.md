# Quick Access and power events for the synthetic Mac client

## Why

[#33](https://github.com/deephatch/deephatch/issues/33) needs a keyboard entry point and timing across the actual WebView boundary. [#28](https://github.com/deephatch/deephatch/issues/28) needs a native signal path for system power transitions. Both use only synthetic local clients.

## What Changes

- Opt in to a configurable Mac shortcut and a focused-window fallback.
- Subscribe to system sleep and wake while distinguishing display sleep.
- Measure warm IPC p95 against 10,000 in-memory titles in an isolated smoke process.
- Leave clipboard actions disabled pending the atomic ownership evidence in [#6](https://github.com/deephatch/deephatch/issues/6).

## Capabilities

### New Capabilities

- `quick-access` covers the Mac entry point, its interaction with native session revocation, and a separate IPC benchmark.

## Impact

The optional Mac feature links pinned global-hotkey and nsworkspace packages. The locked preview, local server boundaries and renderer permission set stay unchanged.
