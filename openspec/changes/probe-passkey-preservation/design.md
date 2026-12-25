# Scope and method

Use the [pinned SDK Login types](https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-vault/src/cipher/login.rs) through the existing development probe. Each run uses an ephemeral SDK symmetric encryption key. The two synthetic entries use distinct fixed markers in place of private keys. They cannot sign. One entry fills all 13 fields. The other omits the four optional user handle, user name, relying-party name and display name fields.

Exercise field-level Login encryption, serde JSON value conversion and SDK decryption twice, changing only the Login username between passes. Compare every field, entry count and order to the original in memory. Check that each stored field differs from plaintext except the creation timestamp, which the SDK represents as ordinary metadata. This check does not claim confidentiality for the entire record.

The SDK's ordinary Login decryption can represent a credential error as absence. The probe requires a present nonempty list, checks individual credential decryption against the aggregate result and compares with the known original. This reference comparison detects omission and reordering even when the remaining fields decrypt successfully. A real client cannot assume it has this reference. No values, SDK errors or serialized records are printed.

## Verification

Run from the repository root with the existing dependencies cached.

```sh
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --offline --features sdk-development-probe --test offline_sdk_probe passkey_tests
```

## Limits

Only the synthetic, field-level SDK representation is exercised. No usable credential, attestation, authenticator, counter advancement, provider, service sign-in, server sync, blob format, export or migration is tested. The existing [development restrictions](../../../KNOWN_ISSUES.md) still apply. This cannot establish passkey portability or recovery.
