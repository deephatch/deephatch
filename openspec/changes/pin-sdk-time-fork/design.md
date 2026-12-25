## Source boundary

The [DeepHatch fork commit](https://github.com/deephatch/sdk-internal/commit/578f543ffa90d7bab18e6c3822fd361d541c10fc) is `578f543ffa90d7bab18e6c3822fd361d541c10fc`. Its parent is [Bitwarden upstream `3523f624a9a24591748b4affb28a9c77963ce9b1`](https://github.com/bitwarden/sdk-internal/commit/3523f624a9a24591748b4affb28a9c77963ce9b1). The fork uses Jiff 0.2.38 for logging and cached timestamps, narrows Schemars features and preserves optional Chrono compatibility for other consumers. It does not modify the upstream cryptographic implementation. Review the fork diff and new upstream changes before any update.

Five manifests pin the full Git revision with SDK default features disabled. The native live and sample OTP wrappers receive the pin through their local adapters. Six lockfiles retain the same package names and versions. The seed helper replaces nine Chrono-related entries with nine Jiff-related entries. No retained package changed version. The default desktop lockfile remains SDK-free.

## Active dependencies

Run the following from the repository root with Cargo 1.100.1 and the pinned sources cached. Inspect the output for `chrono` and `jiff`. The development probe uses dev-dependencies, so include those edges here.

```sh
for target in aarch64-apple-darwin x86_64-unknown-linux-gnu x86_64-pc-windows-msvc
do
  for root in crates/sdk-development-probe crates/sdk-live-fixture-probe crates/synthetic-client crates/synthetic-totp dev/vaultwarden/seed src-tauri/native-live src-tauri/sample-otp
  do
    cargo tree --manifest-path "$root/Cargo.toml" --target "$target" --all-features --offline --locked --prefix none
  done
done
```

All 21 trees selected Jiff. On each target the following results were identical.

| All-features roots | Chrono 0.4.45 |
| --- | --- |
| Live fixture probe, synthetic client, seed helper, native live wrapper | Absent |
| SDK development probe, synthetic TOTP, sample OTP wrapper | Present |

The [desktop inventory](../record-sdk-inventory/design.md) covers nine separate normal and build configurations. Its package counts are unchanged. Only the Jiff and Schemars feature sets changed. The opt-in profiles add Jiff’s `js` feature and drop Schemars’ `chrono04`. Optional Chrono entries remain visible in metadata even when inactive. A lockfile or metadata entry alone cannot establish active linkage.

## Frozen advisory comparison

The [#4 review](https://github.com/deephatch/deephatch/issues/4) compared the upstream parent and signed fork with cargo-deny 0.22.3 and RustSec database `bc59f0e1a3b483937cc168f612e1fee83e0216ec`. Each run used locked, offline resolution with no ignores, `unmaintained = "all"` and `yanked = "deny"`. Include dev-dependencies only for the two probe packages. Each profile was checked once per target above. These scans select individual features, separately from the all-features dependency inspection.

| Root | Feature | Fork advisory result |
| --- | --- | --- |
| Default desktop | Defaults | 3 passed |
| Native live wrapper | `native-live` and `mac-quick-access` separately | 6 passed |
| Seed helper | Defaults | 3 passed |
| Synthetic client | `live-synthetic-collection` | 3 passed |
| SDK live fixture probe | `offline-synthetic-collection-probe` and `live-synthetic-fixture-probe` separately | 6 passed |
| SDK development probe | `sdk-development-probe` | 3 failed |
| Synthetic TOTP | `synthetic-totp` | 3 failed |
| Sample OTP wrapper | `sample-otp` | 3 failed |

The control passed 3 of 30 checks. The signed fork passed 21 of 30. Every failure reported Chrono 0.4.45 ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)). All 27 SDK selections retained p521 0.14.1. No failures were waived.

## Remaining gates

The [development exception](../../../KNOWN_ISSUES.md) remains limited to synthetic use. Dependency-tree inspection does not qualify advisory policy, licenses, platform behavior, live provisioning or redistribution. Keep the remaining Chrono consumers isolated. Re-evaluate the fork when upstream removes the affected dependency and review every pin change against all consumers.
