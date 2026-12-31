## Why

Issue #30 needs a decision at the point of dispatch. Two authorized writers can pass an identical preflight before either edit commits. Successful readback of the last edit cannot establish that the first edit was preserved.

## What Changes

- Deny dispatch by default and block in-place edits without verified exact atomic revision enforcement.
- Require separate permission for synthetic creation.
- Exercise a deterministic race, stale responses and terminal conflict handling.

## Capabilities

### New Capabilities

- `note-write-policy` qualifies the existing offline Secure Note model's dispatch boundary.

## Impact

The Python acceptance model and offline Rust editor enforce the decision. The desktop client remains read-only for server records. No account access, service requests or production dispatch paths are added.
