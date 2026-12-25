## Why

Issue #87 needs evidence that an edit can refuse a stale writer even when both preflights observed the same personal Secure Note revision. The existing dispatch model assumes an atomic commit.

## What Changes

- Exercise one exact conditional update against an isolated SQLite file with two independent writer connections.
- Verify advancement, scope restrictions and rollback through fresh reads.
- Record where the pinned server differs from the proof.

## Capabilities

### New Capabilities

- `note-revision-sqlite` exercises the storage precondition for a synthetic personal note edit.

## Impact

Only offline tests and documentation change. Server writes remain disabled. No server, SDK, account, credentials or real vault data participate.
