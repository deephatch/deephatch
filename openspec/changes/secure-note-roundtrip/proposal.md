# Verify a single synthetic Secure Note change

## Why

A timed-out create can leave a duplicate after a retry. A stale edit can overwrite a concurrent change or drop fields introduced by a newer client. [Issue #30](https://github.com/deephatch/deephatch/issues/30) needs explicit acceptance checks before adding write access.

## What Changes

- Model one personal Secure Note create or edit, followed by a complete resync and an independent read of the selected item.
- Exercise stale state, ambiguous responses, interference, typed extension preservation and session revocation.
- Keep the write path disabled until read-only acceptance and a separate live qualification.

## Capabilities

### New Capabilities

- `secure-note-roundtrip` defines an offline acceptance model for a single bounded synthetic change.

## Impact

The change adds Python tests and a design for future qualification. No client, API, dependency, credential or service changes.
