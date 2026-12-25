# Check synthetic HOTP field preservation

## Why

[Issue #70](https://github.com/deephatch/deephatch/issues/70) needs evidence about storage before any counter-based workflow can be considered. An unrelated Login edit could silently lose a field or change its text.

## What Changes

- Exercise a fictional HOTP marker in the pinned SDK’s Login field through two encrypted round trips.
- Require exact string equality and reject silent loss, rounding, normalization and decryption failures.

## Capabilities

### New Capabilities

- `hotp-field-preservation` defines offline evidence for a known synthetic marker.

## Impact

Only the development probe, this specification and the developer instructions change. The SDK pin, dependencies, application, import planner and service remain unchanged.
