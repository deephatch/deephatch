## Why

Issue #90 adds a standalone Password to the offline sample. People can practice creating, generating and managing a password without inventing a website or username.

## What Changes

- Add a Password option to the temporary item editor with a masked field and the existing generator.
- Support explicit reveal, hide, edit and removal during the active session.
- Update the migration guide to show temporary creation while retaining the no-transfer warning.

## Capabilities

### New Capabilities

- `session-password` covers a standalone fictional password and its session lifecycle.

## Impact

Only the offline sample offers this editor. No additional importer mapping, persistent storage, clipboard access, live writes or new dependency.
