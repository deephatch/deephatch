# Show migration warnings beside blocked sample Logins

## Why

[Issue #96](https://github.com/deephatch/deephatch/issues/96) asks the import preview to distinguish passkeys and counter-based or time-based codes. A general credential warning does not explain why trying a counter-based code can affect access.

## What Changes

- Recognize fixed fictional markers in the two embedded sources and return only omission codes.
- Explain the relevant next steps beside each blocked Login while retaining its earlier reasons for review.
- Keep the existing seven rows, four eligible choices and explicit confirmation per source.

## Capabilities

### New Capabilities

- `sample-credential-warnings` describes the source-specific warnings and blocked handoff.

## Impact

Only synthetic fixtures, the offline preview, sample wrappers, renderer and supporting checks change. No credential transfer, file input, provider access, new IPC, new dependencies or service writes.
