# Prelogin KDF policy

DeepHatch’s native core validates untrusted, already-decoded KDF parameters before they can be passed to a future SDK-backed sign-in adapter. This is validation only: the preview does not derive keys, sign in, or accept server responses.

Bitwarden documents a PBKDF2-SHA256 default of 600,000 iterations and an Argon2id default of 32 MiB, six iterations, and four lanes.[1][3] OWASP gives an Argon2id minimum recommendation of 19 MiB, two iterations, and one lane for password storage.[2] The following choices are DeepHatch policy, not Bitwarden or Vaultwarden compatibility guarantees:

| Parameter | Minimum | Maximum |
| --- | ---: | ---: |
| PBKDF2-SHA256 iterations | 600,000 | 2,000,000 |
| Argon2id iterations | 3 | 10 |
| Argon2id memory (MiB) | 32 | 256 |
| Argon2id parallelism (lanes) | 1 | 8 |
| Argon2id memory × iterations (MiB-passes) | — | 1,024 |

The Argon2id floor is stricter than the cited baseline and preserves the pinned defaults. The combined ceiling rejects combinations that fit the individual bounds but would request excessive work (for example, 256 MiB × five passes). The ceilings are local resource guardrails, not latency promises, and do not substitute for limiting concurrent derivations.

Unknown algorithm IDs, missing required fields, and Argon2id fields on PBKDF2 are rejected. Accepted values are passed through unchanged: no clamping, implicit values, or fallback. The future adapter must reject invalid numeric encodings during decoding, check agreement between authentication and unlock parameters when both are present, and require a `ValidatedKdf` before calling the pinned SDK. Keep that adapter gated until it has verified integration tests.

From the repository root, run `cargo test --locked --offline --test kdf_policy` for the boundary tests and `cargo test --locked --offline --doc` for the construction guard.

## Sources

[1] https://bitwarden.com/help/kdf-algorithms — Bitwarden: Encryption Key Derivation
[2] https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html — OWASP: Password Storage Cheat Sheet
[3] https://github.com/bitwarden/sdk-internal/blob/b4467706d9e45c555f8183bc0040cdda5fc5034e/crates/bitwarden-crypto/src/keys/kdf.rs — Pinned Bitwarden SDK KDF defaults
