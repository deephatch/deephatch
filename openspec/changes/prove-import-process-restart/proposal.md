# Exercise import recovery across process exits

## Why

A simulated lost reply in a running process leaves memory available. [Issue #7](https://github.com/deephatch/deephatch/issues/7) and [issue #32](https://github.com/deephatch/deephatch/issues/32) also need evidence that a fresh process can recover after losing both a create acknowledgement and an upload acknowledgement.

## What Changes

- Reuse the synthetic Rust recovery model across child process exits.
- Record only fixed synthetic markers and verify that the request record remains unchanged during repeated confirmation.
- Exercise missing, stale and contradictory observations and journal entries.

## Capabilities

### New Capabilities

- `import-process-restart` defines the process boundary and evidence required by this test.

## Impact

Only the import preview integration tests create temporary files. No application persistence, dependency or server behavior changes.
