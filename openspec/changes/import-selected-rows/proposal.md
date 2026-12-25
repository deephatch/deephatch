## Why

Issue #81 lets a user add several eligible examples without opening the same preview repeatedly. Partial application would leave users uncertain which rows to retry.

## What Changes

- Replace the single radio choice with keyboard-accessible checkboxes, selection controls and a count.
- Confirm one to four eligible rows from one current source preview as a single in-memory change.

## Capabilities

### New Capabilities

- `import-selected-rows` covers multi-row confirmation and all-or-nothing session updates.

## Impact

The offline sample import wrappers and the shared browse collection change. No file access, server writes, live import or persistence is introduced.
