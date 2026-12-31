## Why

[#138](https://github.com/deephatch/deephatch/issues/138) needs an explicit read-only reveal of a supported personal Login. The offline sample uses invented credentials. Its record type cannot represent synced data or permission checks.

## What Changes

- Support one narrowly defined encrypted Login shape in an opt-in synthetic dataset.
- Validate restrictions before decryption and use the current SDK and native selection path.
- Keep unsupported Login details unavailable. Show the title when the envelope and personal scope permit.

## Capabilities

### New Capabilities

- `synced-login` covers explicit, read-only Login reveal in the synthetic local client.

## Impact

The default fixture, account, origin, SDK pin and session rules stay unchanged. No provisioning, credentials, editing, autofill, clipboard, external navigation, OTP or passkey support is added.
