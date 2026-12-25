## Why

Issue #79 lets people practice generating a fictional Login password without entering their own credentials or leaving the sample editor.

## What Changes

- Offer masked random passwords and short-word passphrases in the offline sample.
- Require an explicit choice before replacing the current draft password.
- Use the existing OS randomness dependency and the current session and focus checks.

## Capabilities

### New Capabilities

- `generate-sample-password` covers offline suggestion generation and disposal.

## Impact

Only the temporary Login editor and its offline host gain this command. There is no new dependency, stored generator state, clipboard action, network request or change to the local Vaultwarden client.
