# Scope and method

Use the existing opt-in [SDK development exception](../../../KNOWN_ISSUES.md) and the [pinned Login types](https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-vault/src/cipher/login.rs). The synthetic HOTP URI contains an invalid Base32 placeholder. Its opaque counter text has leading zeros and represents 2^53 + 1, which a JavaScript Number cannot represent exactly. The probe never parses the URI or converts its counter to a number.

Use an ephemeral SDK symmetric key for field-level encryption. Serialize the encrypted Login to a JSON value, require the stored field to differ from plaintext and deserialize it with the SDK. The SDK can treat a field decryption error as absence. Require direct field decryption and agreement between the Login view and the exact original marker. Edit only the username and repeat. Compare the complete resulting view with the expected edit in memory.

A valid ciphertext containing rounded digits or stripped zeros should fail just as a missing, malformed or wrong-key field does. The reference marker exists only in this synthetic test. No data or SDK errors are printed.

## Limits

No real secrets, OTP generation, counter increment, counter authority, service sync or import. This does not exercise a browser, the application, a full vault cipher, concurrent clients or an export. It provides no guarantee of safe HOTP use across devices.
