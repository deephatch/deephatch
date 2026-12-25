## Why

Issue #69 needs separate, complete examples for the existing Card and Identity editors. The original archived card and incomplete identity must stay blocked.

## What Changes

- Append one synthetic card and one synthetic identity to each embedded source.
- Offer individual session handoff by source and one-based ordinal. Preserve the note-only crate helper.
- Let users select one eligible row at a time in either private import wrapper. Track successful additions per source and ordinal for the current session.
- Keep all preview rows value-free and the general 1PUX loss planner unchanged.

## Capabilities

### New Capabilities

- `import-example-fields` covers typed session records and their validation.

## Impact

Only the opt-in sample consumes the new mappings. No new dependencies, user files, server writes or persistent storage are needed.
