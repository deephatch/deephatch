## Why

The editor and the SDK body edit have separate tests. Neither showed that a dispatched draft survives an encrypted round trip or that an unrelated change prevents confirmation.

## What Changes

Exercise the editor, its existing synthetic qualification and the pinned SDK in one opt-in Rust test. Check the selected detail and complete fictional inventory before dispatch and after acknowledgement.

## Capabilities

### Modified Capabilities

- `note-sdk-preservation` covers an editor dispatch and independent readback.

## Impact

Only the development probe and documentation change. The read-only client, dependencies, journal, protocols and write authority stay unchanged.
