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

Unknown algorithm IDs, missing required fields, and Argon2id fields on PBKDF2 are rejected. Accepted values are passed through unchanged: no clamping, implicit values, or fallback.

The isolated `crates/prelogin` decoder requires `kdfSettings` and a nonblank explicit `salt`, caps input at 8,192 bytes and salt at 1,024 UTF-8 bytes, rejects unknown or duplicate fields, and checks the wire integer types before invoking this policy. A valid non-null flat alias set must match the structured settings exactly; null aliases are treated as absent, never as a fallback source. The decoder returns only categorized errors, with no server text or salt in diagnostics. It is not linked to the desktop preview or SDK. The future transport must cap its read before buffering; the SDK adapter must also check agreement between authentication and unlock parameters when both are present.

The local Vaultwarden 1.37.5 fixture returns `salt: null`, and the pinned SDK has a compatibility rule for absent salt based on the account email.[4] The default decoder still reports `MissingSalt` for null or missing salt. The separate `vaultwarden-loopback-fixture` feature permits only explicit JSON `null`, and only when the caller supplies the verified final HTTPS password-prelogin endpoint at `127.0.0.1:18280` and the synthetic round-trip account bound to the request. The alternate path carries salt provenance, preserves explicit server salt unchanged, and still applies the same size, KDF, and alias checks. Missing fields, other accounts, or other endpoints do not qualify. The transport, not the decoder, must verify TLS and reject redirects before it calls this path. The default desktop preview has no fixture transport. The opt-in multi-item client has its own endpoint at `127.0.0.1:18281` and distinct salt provenance. Neither fixture accepts the other’s prelogin context.

From the repository root, run `cargo test --locked --offline --test kdf_policy` for the policy tests, `cargo test --locked --offline --doc` for the construction guard, and `cargo test --manifest-path crates/prelogin/Cargo.toml --locked` for the wire decoder tests. To test the separately gated fixture behavior, add `--features vaultwarden-loopback-fixture` to the prelogin test command.

## Sources

[1] https://bitwarden.com/help/kdf-algorithms — Bitwarden: Encryption Key Derivation
[2] https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html — OWASP: Password Storage Cheat Sheet
[3] https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-crypto/src/keys/kdf.rs — Pinned Bitwarden SDK KDF defaults
[4] https://github.com/bitwarden/sdk-internal/blob/3523f624a9a24591748b4affb28a9c77963ce9b1/crates/bitwarden-auth/src/login/login_via_password/password_prelogin_response.rs — Pinned SDK modern prelogin response conversion
