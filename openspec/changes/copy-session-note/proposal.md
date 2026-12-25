## Why

Issue #88 lets a person keep the original temporary sample note when trying out changes.

## What Changes

- Add a Save as copy action while editing an eligible temporary Secure Note.
- Require a different title and create a separately editable item without replacing the source.

## Capabilities

### New Capabilities

- `session-note-copy` covers selection-bound creation of a temporary note copy.

## Impact

Only sample builds with the existing temporary note editor expose the command. No persistent files, SDK changes, live writes or extra permissions.
