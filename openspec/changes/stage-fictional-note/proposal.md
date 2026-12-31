## Why

Issue #137 needs evidence that native code can select and preserve a specific fictional Secure Note even when titles collide. Aggregate candidate counts cannot establish that.

## What Changes

- Route bounded fictional 1PUX bytes through the checked inventory and loss planner.
- Support one explicitly selected personal Secure Note with a consumed approval or cancellation.
- Prove the result in memory and retain the aggregate-only inventory interface.

## Capabilities

### New Capabilities

- `fictional-note-staging` covers selected native staging without writes.

## Impact

The existing import-preview crate adds a native API and synthetic tests. No new dependencies, persistence, file access, renderer, live backend or desktop picker changes.
