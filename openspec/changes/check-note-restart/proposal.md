## Why

Issue #30 needs evidence that losing the writing process cannot turn an uncertain Secure Note operation into an automatic retry.

## What Changes

- Exit a child process immediately after simulated acceptance or after saving a validated acknowledgement marker.
- In a fresh process require a complete read and a separately requested detail before verification.
- Reuse the offline model for create and edit. Keep ambiguous outcomes unresolved.

## Capabilities

### New Capabilities

- `note-restart` covers synthetic process interruption and read-only reconciliation.

## Impact

Only Python tests and the offline test model change. No client, service, account, credentials or real note data participate.
