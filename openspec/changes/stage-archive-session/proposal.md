## Why

Issue #140 connects the selected note rehearsal to a temporary sample session so duplicate titles, explicit approval and masked readback can be exercised together.

## What Changes

- Add a third built-in source with two eligible notes sharing a title and one inactive note.
- Bind one approval to the checked ZIP and the existing session preview. Keep the two seven-row sources unchanged.
- Test the archive adapter, native owner, keyboard handling, collision consent and lock cleanup.

## Capabilities

### Modified Capabilities

- `fictional-note-staging` gains opt-in session publication.

## Impact

Only sample-enabled wrappers expose this source, including the private OTP sample sharing this adapter. No filesystem intake, backend, added IPC command, persistence, or changes to the inventory executable.
