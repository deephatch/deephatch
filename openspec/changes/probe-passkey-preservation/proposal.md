# Check synthetic passkey field preservation

## Why

[Issue #68](https://github.com/deephatch/deephatch/issues/68) needs a way to tell whether an unrelated Login edit can retain existing passkey fields. A missing credential or altered field must fail the check.

## What Changes

- Add an offline test module to the opt-in SDK development probe.
- Compare synthetic credential lists before and after an unrelated username change, including order and optional field presence.
- Reject partial, malformed or undecryptable fixture results with fixed diagnostics.

## Capabilities

### New Capabilities

- `passkey-field-preservation` describes the evidence required for the offline example.

## Impact

This change adds test-only code under the existing SDK development exception. It leaves manifests, lockfiles, shipping code and the import planner untouched. No provider integration, credential generation, server interaction or real-account operation is included.
