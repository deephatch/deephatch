## Scope

Exercise the [pinned SDK cipher implementation](https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-vault/src/cipher/cipher.rs) in field-level mode with a generated in-memory wrapping key and a fictional personal note. This is the SDK's serialized Cipher representation. It does not test a server request or response, blob format, attachments, network, revision advancement, official-client compatibility or key erasure.

## Decisions

Use the installed pin's EncryptMode::Legacy and Cipher decryption. Compare the full view to an independently defined fixture including ID, folder, dates, favorite, permissions flags, reprompt, ordered custom text and hidden fields. Account for the newly generated item key on the initial read, then require the same key and all other fields except the body on the second read. Keep assertions value-free. Search serialized envelopes for accidental disclosure of the fixed synthetic text markers.

The pinned [Secure Note decoder](https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-vault/src/cipher/secure_note.rs) can normalize an unfamiliar subtype to Generic and omit unrecognized properties. The generic model's opaque nested extension therefore remains unqualified here. Require the exact Generic shape before decoding. Restrict input to the probe's own compact JSON within 8 KiB, check a closed top-level key set, reject duplicate keys via exact compact reserialization, and compare the SDK's serialized shape before decryption.

Some field failures can yield missing values. Require complete equality with the known synthetic fixture before rewriting. This comparison depends on a known original and cannot establish arbitrary record safety. Leave real edits disabled.
