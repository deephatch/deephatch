# Native example and integration boundary

The `synthetic-totp` feature on `crates/synthetic-totp` enables the pinned [Bitwarden SDK generator](https://github.com/deephatch/sdk-internal/blob/578f543ffa90d7bab18e6c3822fd361d541c10fc/crates/bitwarden-vault/src/totp.rs). It uses the public SHA-1 example from [RFC 6238 Appendix B](https://www.rfc-editor.org/rfc/rfc6238.html#appendix-B). This predictable sample must never protect an account.

The only public function is `deephatch_synthetic_totp::current_code() -> Option<SampleCode>`. It takes no parameters. The SDK receives the native wall-clock timestamp used to compute expiry. Before handing off a result the adapter rechecks that the clock did not roll back or pass the boundary. SDK errors map to absence. The adapter does not derive Debug or Serialize for its result, log, use a clipboard, accept an arbitrary time or expose a seed API.

Only a separate, opted-in host may call this function for the selected built-in Login after explicit reveal. The host must validate the active session and selection and return only `code` and `expires_at_ms`. Reject stale responses and clear the display by expiry, on hide, selection change, search, focus loss and lock. Do not include codes or seeds in lists, titles, searches, clipboard or diagnostics. HOTP requires separate design and no counter is read or advanced here.

## Dependency verification

The adapter has no default dependency edges. Run the following in its directory with the pinned dependencies cached.

```sh
cargo test --frozen --features synthetic-totp
cargo clippy --frozen --all-targets --features synthetic-totp -- -D warnings
cargo tree --frozen --edges normal,build
cargo tree --frozen --features synthetic-totp --edges normal,build --target aarch64-apple-darwin
cargo metadata --frozen --features synthetic-totp --format-version 1 --filter-platform aarch64-apple-darwin
```

Matching unique package names and versions from normal and build edges to declared metadata licenses gave the following counts including the adapter.

| Target | Default | Enabled | Bitwarden packages enabled |
| --- | ---: | ---: | ---: |
| aarch64-apple-darwin | 1 | 312 | 27 |
| x86_64-unknown-linux-gnu | 1 | 311 | 27 |
| x86_64-pc-windows-msvc | 1 | 310 | 27 |

The union of 317 packages has no missing license declarations. All 27 SDK packages declare `GPL-3.0-only OR LicenseRef-Bitwarden-SDK`, including collections, SSH, sync and vault. Notable combined declarations are `Apache-2.0 AND ISC` for ring and `(MIT OR Apache-2.0) AND Unicode-3.0` for unicode-ident. This records metadata only. It does not qualify a desktop wrapper or grant release approval.

Before the [fork change](../pin-sdk-time-fork/design.md), frozen cargo-deny 0.22.3 checks with advisory database `bc59f0e1a3b483937cc168f612e1fee83e0216ec`, unmaintained set to all and no ignores passed all three default graphs. All three enabled graphs failed solely on transitive chrono 0.4.45, [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543). Keep the adapter under the synthetic development scope in [Known issues](../../../KNOWN_ISSUES.md). Any wrapper needs its own lockfile and advisory check.

## Sample desktop integration

The isolated `src-tauri/sample-otp` debug wrapper supplies the SDK function and the same embedded import adapter as `sample-import`. Only this wrapper installs the function. The desktop feature enables a native function pointer and command without adding SDK dependencies to the shared host. The default preview, existing sample and live manifests and lockfiles acquire no SDK dependency from this integration.

The serialized native owner checks the packaged document, focus, generation, session permit, current selection, snapshot identity, fixed ID and sample Login kind before calling the adapter. Requests contain only the session and ID. The host rejects malformed digits, expired codes and expiry timestamps outside the current 30-second interval. Responses contain no seed or adapter diagnostic. The renderer checks time and request freshness again, hides the other detail section and clears values at expiry or dismissal.

The earlier frozen cargo-deny checks with the same database, unmaintained setting and target triples as the adapter passed the three inactive wrapper graphs. The six checks with `sample-otp` and all features failed only on RUSTSEC-2026-0543. All 27 Bitwarden packages in each all-features wrapper graph declare `GPL-3.0-only OR LicenseRef-Bitwarden-SDK`. No advisory was ignored. These checks do not authorize distribution.
