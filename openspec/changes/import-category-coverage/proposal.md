## Why

Issues #66 and #68 require a clear distinction between recognizing a 1Password category, displaying a synthetic example, creating an item and preserving its contents. Passkeys require separate sign-in verification.

## What Changes

- Provide a static coverage matrix for every published category and separate guidance for custom or unknown templates.
- Connect verified identifiers to bounded category counts and individual loss rows.
- Provide fixed review guidance for authentication methods, files and history, even when the export contains no marker.

## Capabilities

### New Capabilities

- `import-category-coverage` supplies offline classification and migration guidance.

## Impact

The synthetic Rust import preview and opt-in desktop sample gain an offline, keyboard-accessible migration guide. No dependencies, personal data, server writes, passkey extraction, signing or provider permissions are added.
