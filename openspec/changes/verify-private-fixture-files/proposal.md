# Verify private fixture files before reading

## Why

The Mac client opened a pathname after checking its metadata. The independent synthetic verifier checked file identity but did not enforce the provisioner's directory policy. Neither reader checked ownership on the open descriptor.

## What Changes

- Share a bounded Unix reader with fixed fixture locations and descriptor checks.
- Compile password-file access only into developer smoke and integration tests.
- Verify offline behavior with disposable files and refresh the SDK inventory.

## Capabilities

### New Capabilities

- `private-fixture-files` checks the local synthetic client's inputs.

## Impact

Only the separate debug client and developer tests change. No credential store, real data support, server choice, write capability, release authorization or installer is added.
