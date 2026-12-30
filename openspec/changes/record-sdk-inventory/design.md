# Desktop Cargo metadata inventory

## Reproduce the evidence

The [inventory](../../../docs/sdk-inventory.json) uses the manifests and locked dependencies in this checkout including the [Mac power observer](../observe-local-mac-power/design.md), Cargo 1.100.1 on Apple Silicon and [DeepHatch SDK fork 578f543f](https://github.com/deephatch/sdk-internal/commit/578f543ffa90d7bab18e6c3822fd361d541c10fc). Run from the repository root with Python 3.9 or newer and a populated Cargo cache. Use the same Cargo version when comparing snapshots.

```sh
python3 -B dev/sdk_inventory.py
python3 -B -m unittest discover -s tests -p test_sdk_inventory.py -v
```

The first command compares a freshly generated report with the checked-in file. Exit 1 indicates drift. Exit 2 indicates incomplete evidence. Inspect the changes before regenerating with `python3 -B dev/sdk_inventory.py --write`. The second command tests the stored report and generator with synthetic metadata, without invoking Cargo. Avoid publishing raw metadata, which can include local paths.

The generator invokes `cargo metadata --locked --offline --format-version 1 --filter-platform TARGET` with the manifest and optional feature recorded for each profile. It does not build the application. The default profile uses the desktop manifest and its normal defaults. The live and quick profiles use the separate native-live manifest with `native-live` and `mac-quick-access`, respectively.

| Metadata profile | aarch64-apple-darwin | x86_64-unknown-linux-gnu | x86_64-pc-windows-msvc | SDK packages per target |
| --- | ---: | ---: | ---: | ---: |
| default | 233 | 265 | 243 | 0 |
| live | 454 | 469 | 445 | 23 |
| quick | 455 | 469 | 445 | 23 |

## Interpret the report

Each package key combines name and version. Its source refers to the exact registry or SDK source, or a repository-relative entry in `local_manifests`. Groups in `selections` identify the graphs sharing one resolved feature list. The 559 distinct entries cover 529 registry packages, 23 SDK packages and seven local packages. License strings retain the manifests' spelling. A null expression indicates missing metadata. The license-file flag records presence only.

Lockfile hashes normalize CRLF to LF. The resolved SHA-256 covers the sorted projection of package names and versions, source labels, declared licenses, license-file flags, features and sorted dependency edges classified as normal or build. Compare the source table and lock hashes alongside this digest. The tool refuses unknown sources, package identity collisions, duplicate nodes, inaccessible roots and unexpected edge kinds. It never serializes Cargo IDs, raw manifest paths or license file paths.

The shortest routes in `review_paths` include build and optional edges visible in metadata. They can overstate active dependencies. In particular, the default metadata includes a path through `tauri-utils` and `serde_with` 3.25.0 to `chrono` 0.4.45. This normal dependency is optional and renamed `chrono_0_4`. The selected `serde_with` features are alloc, default, macros and std. Their weak feature forwarding does not activate that dependency.

For an independent check of active normal and build edges, run the following read-only commands in a POSIX shell.

```sh
for target in aarch64-apple-darwin x86_64-unknown-linux-gnu x86_64-pc-windows-msvc
do
  cargo tree --locked --offline --manifest-path src-tauri/Cargo.toml --target "$target" -e normal,build -i chrono
  for feature in native-live mac-quick-access
  do
    cargo tree --locked --offline --manifest-path src-tauri/native-live/Cargo.toml --features "$feature" --target "$target" -e normal,build -i chrono
  done
done
```

At the [fork pin](../pin-sdk-time-fork/design.md), all nine active trees exclude Chrono. The shortest metadata paths to Chrono now go through `serde_with` 3.24.0 on the six opt-in profiles. Those profiles use Jiff 0.2.38 through `bitwarden-core`. The earlier upstream pin included an active path to Chrono through `bitwarden-core`. Advisory and runtime checks require separate evidence.

## Review still required

The 23 SDK packages declare `GPL-3.0-only OR LicenseRef-Bitwarden-SDK`. Five registry packages declare MPL-2.0 across the nine projections. The Linux projections also include target-lexicon under `Apache-2.0 WITH LLVM-exception`. Both live-mac and quick-mac use [deephatch-nsworkspace](../../../vendor/nsworkspace-0.2.0/README.md), counted as local because Cargo resolves it by path. Its upstream MIT notice is retained. Only quick-mac adds global-hotkey. These statements describe manifest declarations. Review actual license texts, third-party notices, corresponding source materials, packaged resources, native libraries and the final artifact separately. The [open qualification gates](../../../KNOWN_ISSUES.md) remain in effect.

## Compare the Mac Quick Access notice packet

Use Python 3.11 or newer on Apple Silicon macOS with a populated offline Cargo cache. Keep the external packet outside the checkout. Set `NOTICE_PACKET` to its directory, then run from the repository root.

```sh
python3 -B -m dev.sdk_notices "$NOTICE_PACKET"
python3 -B -m unittest discover -s tests -p test_sdk_notices.py -v
```

The first command checks the pinned index, exact inventory and lockfile bytes, the resolved metadata fingerprint and the active normal and build graph. It compares the source and declaration for each package, registry checksums from the lockfile, local license bytes and every referenced document. It does not execute packet scripts or verify unrelated files. Exit 1 means evidence changed or was unavailable. Investigate before reviewing a replacement index. The tests use synthetic inputs only.

A match means the same evidence still covers the same graph. The 436 active packages include one standalone document gap with an embedded header, 16 with upstream-only evidence and 23 with SDK root documents. The 19 metadata-only packages are outside this comparison. Artifact inspection, corresponding source and distribution review remain open under [#4](https://github.com/deephatch/deephatch/issues/4).

## Compare local Mac Quick Access sources

With the same trusted packet and a quiet Apple Silicon Mac Cargo cache, run:

```sh
python3 -B -m dev.sdk_sources "$NOTICE_PACKET"
python3 -B -m unittest discover -s tests -p test_sdk_sources.py -v
```

The source check first requires a successful packet comparison. It uses the checked normal and build package list and the standard Cargo registry cache layout. Each compressed registry archive must match the reviewed checksum before any member is read. Compare every regular member with its unpacked source file without extracting the archive. Check packaged document paths and bytes and the recorded selectors header. Upstream-only candidate documents remain outside the archive comparison.

For each selected SDK package compare tracked file bytes with Git blob IDs from the pinned revision. Include the workspace manifest and referenced root documents. Disable Git replacement objects and lazy fetching. Missing sources or drift return exit 1 with a fixed diagnostic. No package sources, notice documents or local paths are written to the report.

This is a file-content check against trusted local caches. It does not check extra files, file modes, generated sources, local project sources beyond the existing notice checks, the whole SDK workspace, host libraries, toolchains or a packaged executable. It cannot establish exactly which files were compiled, reproduce a binary or demonstrate a complete corresponding source delivery. The standalone notice gap, upstream-only evidence, applicable terms and distribution review remain open under [#4](https://github.com/deephatch/deephatch/issues/4).
