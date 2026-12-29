# Replay Windows lock and power messages in native owner tests

## Why

The shared owner accepts classified lifecycle events. [Issue #28](https://github.com/deephatch/deephatch/issues/28) also needs evidence that Windows messages are distinguished by family, reason and session before they reach that owner.

## What Changes

- Exercise Win32 message classification with synthetic values in the native local host library tests.
- Verify both pending sign-in and active session behavior without registering a window or changing machine state.

## Capabilities

### New Capabilities

- `windows-lifecycle-replay` defines the test boundary for Windows session and power messages.

## Impact

Test code only. The existing desktop matrix runs the replay. No new dependencies, permissions, operating system listeners or renderer commands.
