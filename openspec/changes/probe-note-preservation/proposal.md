## Why

Issue #30 needs evidence that the pinned Bitwarden SDK can preserve the complete supported synthetic Secure Note through a body edit. An in-memory JSON model alone cannot demonstrate SDK behavior.

## What Changes

- Serialize and reopen SDK-encrypted personal notes before and after a synthetic body edit.
- Check the full decrypted view and reject incompatible shapes before re-encryption.

## Capabilities

### New Capabilities

- `note-sdk-preservation` covers the offline SDK example.

## Impact

Only the opt-in SDK development test target changes. Dependencies, production builds, permissions and write paths stay unchanged.
