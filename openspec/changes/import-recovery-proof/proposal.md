# Check synthetic import losses and recovery

## Why

An empty active item can disappear from the loss report. A matching ZIP name can hide a damaged stream. A client interrupted during upload needs a safe way to decide whether it can continue.

## What changes

- Account for every synthetic source item and validate each attachment stream before reporting.
- Extend the in-memory recovery tests to cover an attachment with a lost reply.

## Capabilities

### New capabilities

- `import-recovery` covers the offline preview and recovery simulator for #7, #31 and #32.

## Impact

Only the isolated import preview crate and its tests change. Destination mappings and live writes remain disabled.
