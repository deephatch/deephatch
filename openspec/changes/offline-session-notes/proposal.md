## Why

Issue #58 needs a way to try creating and finding a Secure Note without a writable account, durable secrets or a server mutation.

## What Changes

- Add an accessible New Secure Note dialog to the unlocked offline sample.
- Replace the native session snapshot after validation, then search, select and reveal through the existing guarded commands.
- Remove additions and drafts on lock. Preserve the locked shell and live client boundaries.

## Capabilities

### New Capabilities

- `offline-session-notes` covers transient note creation in the offline sample.

## Impact

Affects the opt-in sample, immutable browse snapshot construction, desktop smoke and synthetic renderer tests. Live writes under #30 remain gated.
