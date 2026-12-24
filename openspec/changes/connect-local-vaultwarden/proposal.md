# Connect the Mac development client to a local synthetic vault

## Why

The offline browser demonstrates the interaction model. A developer also needs evidence that the native client can authenticate against the isolated #22 fixture, read an encrypted collection and revoke access to its contents.

## What changes

- Add an explicitly selected local development client with a password prompt and one fixed synthetic account.
- Verify read-only browsing of five server-backed items including duplicate titles and Unicode.
- Preserve the locked preview, credential-free sample, one-note probe, and #4 release gate.

## Capabilities

### New capabilities

- `local-vaultwarden-client` covers the developer-only sign-in and session lifecycle.
