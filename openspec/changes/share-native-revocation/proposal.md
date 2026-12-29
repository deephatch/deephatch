# Share native revocation across desktop targets

## Why

[Issue #28](https://github.com/deephatch/deephatch/issues/28) requires the native owner to reject a late unlock on every supported desktop. Only Mac tests exercised the local host's publication lock and generation change together.

## What Changes

- Move the classified event transition out of the Mac observer into the shared native owner.
- Exercise synthetic session lock, suspend, repeated resume and display sleep on the three desktop CI targets.

## Capabilities

### Modified Capabilities

- `native-vault-lifecycle` covers serialization of native local host publication and revocation.

## Impact

The Mac observer keeps its existing event mapping and notification schedule. No new event source, permission, dependency, renderer command or clipboard operation is introduced.
