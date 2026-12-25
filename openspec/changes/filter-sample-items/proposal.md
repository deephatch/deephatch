# Filter offline sample items by type

## Why

[Issue #98](https://github.com/deephatch/deephatch/issues/98) asks for a way to browse one category among the sample’s 22 item types. Titles alone can be ambiguous, particularly when items of different kinds share a name.

## What Changes

- Add a keyboard-accessible **Filter by type** selector to the offline sample sidebar.
- Combine the selected type with native title search and explain how to recover from empty results.
- Clear stale details and ignore late replies when the filter changes. Return to **All types** when opening Quick Access, locking or successfully creating, editing or importing items.

## Capabilities

### New Capabilities

- `sample-type-filter` defines the accessible category filter and its session behavior.

## Impact

Only the offline sample and its tests and documentation change. The default desktop and local Vaultwarden client gain no filter. The existing title search command, summary fields and item authorization rules stay unchanged.
