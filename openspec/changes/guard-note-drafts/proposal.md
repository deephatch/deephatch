## Why

A delayed save can arrive after a lock or after the user selects another note. A lost acknowledgement can hide a successful write. Desktop and future CLI callers need the same decision about when to keep a draft, confirm a save or stop.

## What changes

- Add an offline Rust model for one selected personal Secure Note body under #30. Exercise explicit changes, conflict review, one dispatch, fresh readback and revocation without vault access.
- Define the boundary for a parallel private Mac exercise with disposable synthetic data. It limits edits to three fixed texts identified by lantern color, reads locally through the SDK from a verified SQLite snapshot to avoid changing signed-in device state, and sends exact-revision writes only over restricted HTTPS.
- Leave product writes disabled. No server patch, private exercise code, credentials, endpoints, GUI or CLI commands ship here.

## Impact

The core and its tests gain an in-memory guard. Existing compatibility checks, restart proofs, read-only flows and temporary sample editing remain independent.
