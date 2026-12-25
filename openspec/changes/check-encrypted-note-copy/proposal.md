## Why

Issue #86 requires evidence that an encrypted Secure Note copy can coexist with a same-title original across process boundaries.

## What Changes

- Use the existing opt-in SDK probe to create an encrypted original and copy with distinct IDs and keys.
- Simulate lost acknowledgement and verify both files after separate restarts.

## Capabilities

### New Capabilities

- `encrypted-note-copy` covers synthetic encrypted file publication and fresh-process readback.

## Impact

The developer test uses the current locked SDK. It adds no client storage, service, dependency or application write command.
