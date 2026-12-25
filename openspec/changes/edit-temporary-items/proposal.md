# Edit and remove temporary sample items

## Why

[Issue #63](https://github.com/deephatch/deephatch/issues/63) lets people correct or discard examples while keeping the sample source and live fixture unchanged.

## What Changes

- Offer editing, cancellation and confirmed removal for current session items.
- Reuse typed creation validation and update title search after every mutation.
- Reject stale selections, revisions and sessions.

## Capabilities

### New Capabilities

- `temporary-item-changes` covers editing and removing session-created items.

## Impact

The offline sample renderer, native owner and immutable browse snapshot change. No dependency, file access, server write or live command is added.
