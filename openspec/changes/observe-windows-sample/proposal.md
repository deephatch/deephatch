## Why

The Windows proof exercised a test owner. Issue #28 also needs a path from the current Windows session to the actual native fictional owner and its renderer.

## What Changes

- Build a separate opt-in Windows executable with the existing hidden listener and a guarded desktop host.
- Check session status before admitting requests, revoke the owner on lifecycle events and fail closed on observation failure.
- Exercise private-window delivery and teardown, test the host and build the target on Windows CI.

## Capabilities

### Modified Capabilities

- `windows-lifecycle-replay` gains explicit opt-in sample support.

## Impact

Only the isolated proof package gains a desktop dependency. No default host dependency, capability, live service, distribution or release changes.
