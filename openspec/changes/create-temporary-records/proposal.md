# Create sample cards and identities

## Why

[Issue #61](https://github.com/deephatch/deephatch/issues/61) asks for safe examples of card and identity creation without a live write or persistent storage.

## What Changes

- Offer three item types in the offline sample dialog.
- Accept fictional names, four invented digits or a made-up alias and construct synthetic fields in native code.
- Reuse the current session, title search, selection and explicit reveal flow.

## Capabilities

### New Capabilities

- `temporary-records` covers creating and discarding sample cards and identities.

## Impact

The sample renderer, native command parser and in-memory browse snapshot change. The default preview and local Vaultwarden build gain no command. No dependency, clipboard access, persistence or network integration is added.
