# Desktop packaging and updates

Public distribution and updater enablement require closure of [SDK qualification #4](https://github.com/deephatch/deephatch/issues/4), a completed independent security assessment with release-blocking findings resolved, and evidence for the [desktop architecture release criteria](deephatch_cross_platform_desktop_client_architecture.md#5-hardening-and-release-criteria). The [SDK development exception](../KNOWN_ISSUES.md) permits synthetic work only. Today the locked desktop preview runs locally from source. Installer bundling, updater artifacts, and the in-app updater are disabled, and desktop CI builds and tests the preview.

## Distribution threat model

This supplements the [desktop threat model](deephatch_cross_platform_desktop_client_architecture.md#11-threat-model). A compromised build runner, publish account, host, or mirror could substitute installers, redirect downloads, or replay signed releases with known vulnerabilities. Signing keys authorize code that can access an unlocked vault. Treat source review, the build runner, the signer, publication, and client verification as separate trust boundaries. The architecture's scope for compromised devices continues to apply.

| Platform | Proposed release policy |
| --- | --- |
| macOS | Use Developer ID to sign the app and any executable helpers with the required hardened runtime and only the entitlements they need. Sign a PKG with Developer ID Installer if that format is selected. Submit the distribution for notarization, staple the ticket to the supported artifact, and check signature, ticket and Gatekeeper acceptance on a clean Mac. [Apple notarization workflow](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow/) |
| Windows | Authenticode-sign the installer and shipped executables, obtain trusted timestamps, and verify the signatures, publisher identity and timestamp on clean supported Windows releases. [Microsoft SignTool guidance](https://learn.microsoft.com/en-us/windows/win32/seccrypto/using-signtool-to-sign-a-file) |
| Linux | Choose and qualify a specific package format and channel. Require verification using the channel's signed repository metadata or an authenticated manifest that binds the package digest to the release. Use scoped repository trust and test actual verification and upgrade behavior on the supported distributions. [Debian archive authentication](https://manpages.debian.org/trixie/apt/apt-secure.8.en.html) |

Release signing must use protected keys separated from publication credentials and unavailable to pull request builds and ordinary CI. Sign only artifacts traceable to the reviewed source revision, dependency locks, build inputs, and target. Verify the exact final artifacts before publishing and record their digests, signatures, signer identities, and platform checks.

## Update verification and rollback prevention

If an in-app updater is approved, use a reviewed updater and standard signed metadata, with trusted verification keys provisioned through the installed app. Use HTTPS and verify signed metadata and the downloaded artifact before executing anything. Authenticate the release version, channel, platform, architecture, and artifact digest together. Fail closed on missing, invalid, expired, or mismatched metadata, signatures, or payloads. Tauri artifact signatures alone do not establish freshness or bind every feed field. [Tauri updater](https://v2.tauri.app/plugin/updater/), [The Update Framework specification](https://theupdateframework.github.io/specification/latest/)

Enforce an authenticated minimum supported release and a durable monotonic version floor per channel. Reject replayed metadata and same-version or older updates, including when a server requests a downgrade. Preserve verification and the last working install across interrupted downloads and failed installs. Test tampered artifacts, expired metadata, replay after restart, wrong targets, key rotation, and interrupted installs for each approved channel.

## Release recovery and diagnostics

Pause publication and rollout for a bad release. Ship the fix or reviewed known-good code as a newly signed, higher-version release after verifying encrypted state and migration compatibility. If signing trust is compromised, stop the affected channel, revoke or rotate trust through the reviewed recovery path, and require verified manual reinstall if clients cannot authenticate the replacement trust. Rehearse recovery, including interruption and reinstall, on synthetic data without erasing encrypted vault state or lowering the version floor.

Use allowlisted diagnostic fields such as release version, target, and fixed error codes. Keep vault content, credentials, keys, tokens, import payloads, account and item identifiers, sensitive URLs, and local paths out of installer, updater, crash, CI, and support output. Disable application core dumps and automatic crash submission. Verify emitted diagnostics and support bundles with synthetic canary values before enabling distribution.
