# DeepHatch

DeepHatch is a planned keyboard-first desktop password manager for Windows, macOS, and Linux (GNOME). Bitwarden Cloud and Vaultwarden are separate compatibility targets, not claims of current support.

## Current status

**Development only.** The default desktop preview opens a locked window with no credential input, vault commands, or Bitwarden SDK linkage. There is no installable release. A separate [Mac development client](#try-the-local-vaultwarden-client-on-macos) targets one disposable Vaultwarden account. General account sign-in, editing, import, and OS lock or clipboard integration are pending. SSH agent, OS passkey-provider integration, and local `dhc` IPC are also disabled.

The [opt-in developer probe](#run-the-live-synthetic-sdk-proof-on-macos) demonstrated sign-in, read-only sync and decryption of one Secure Note, and local access revocation against the dedicated synthetic Vaultwarden fixture on macOS ARM64. That evidence applies to the pinned fixture and test path. Production Vaultwarden and Bitwarden Cloud compatibility remain unverified. The native session gate, [prelogin validation](docs/kdf-policy.md), clipboard policy, and offline 1PUX inventory have isolated tests.

Use only synthetic fixtures. Keep real credentials, vault data, `.1pux` exports, and production endpoints out of this checkout. The [SDK development exception](KNOWN_ISSUES.md) remains limited to synthetic work, with SDK qualification and distribution outstanding under [#4](https://github.com/deephatch/deephatch/issues/4). The [desktop architecture](docs/deephatch_cross_platform_desktop_client_architecture.md) governs hardening and release criteria. The [desktop packaging and update policy](docs/desktop-packaging.md) records the distribution gates and planned release controls. The [encrypted cache and recovery design](docs/encrypted-cache.md) has a synthetic acceptance model. The native vault service keeps vault state in memory. The desktop preview has no offline unlock or persistent cache.

The [Bitwarden Cloud qualification plan](docs/bitwarden-cloud-qualification.md) defines future synthetic runs and evidence requirements. Its matrix starts unverified.

The first planned production target is an explicitly matched DeepHatch client and temporary Vaultwarden server fork. The separate Jiff-based Bitwarden SDK fork is a client dependency. The [offline compatibility model](openspec/changes/check-matched-pair/design.md) checks hypothetical build pairs for protocol v1, limited to exact-revision personal Secure Note body edits. Protocol numbers are independent of product releases. No pair is approved here, v2 is reserved, and live writes stay disabled. Retiring the server fork requires separate qualification of upstream Vaultwarden and Bitwarden.

Run `cargo test --locked --offline --test matched_pair` to exercise the synthetic policy without an account or server.

Run `cargo test --locked --offline --test note_editor` to check the [offline Secure Note draft model](openspec/changes/guard-note-drafts/design.md). It retains a conflicting draft for review while unlocked and blocks another save after an uncertain outcome, even across lock. The default editor keeps state in memory and never contacts a server. Before dispatch, the trusted caller must supply a [fresh selection snapshot](openspec/changes/check-note-dispatch/design.md). The editor checks note identity, personal Secure Note status, exact revision and original body before marking a request pending. This local check cannot prevent another writer from changing the server between observation and save.

On Unix, run `cargo test --locked --offline --test note_journal` to exercise the optional [restart guard](openspec/changes/guard-note-restart/design.md) in fresh processes. The synthetic driver saves only one byte in a private test directory. An interrupted save blocks further dispatch until independent resolution. Missing or invalid state stops the driver.

## Desktop appearance

The [desktop design](openspec/changes/design-accessible-desktop/design.md) uses a navy toolbar, a coastal search area and an expanded row for the selected item. The default build shows a locked preview. To explore the controls, [run the native sample vault on macOS](#run-the-native-sample-vault-on-macos) with fictional data.

- Open **Settings** to choose System, Light or Dark. Set text and control size from 90% to 200% independently of Compact or Comfortable item spacing. These preferences last for the current window.
- In the vault, search titles and press **Down Arrow** to move into the results. **Enter** selects a row. Use the named reveal action to inspect its contents. Opening Settings hides revealed contents.
- Choose **Quick Access** or press **Command K** or **Ctrl K** in the unlocked window. System appearance uses a dark background here. **View in vault** returns to the selected row with its contents concealed. With no selection, choose **Back to vault**.

The [implementation notes](openspec/changes/design-accessible-desktop/implementation.md) distinguish available controls from proposed workflows. The design adds no clipboard, server or credential permissions.

## Specifications and design changes

Use [OpenSpec](https://openspec.dev/) for new and substantively revised specifications and designs. The [native vault lifecycle](openspec/specs/native-vault-lifecycle/spec.md) is the first baseline in `openspec/specs/`. Review proposed changes in [openspec/changes/](openspec/changes/). The existing architecture remains the reference for hardening and release criteria. Record future changes to its design in OpenSpec.

With the [OpenSpec CLI](https://github.com/Fission-AI/OpenSpec/blob/main/docs/getting-started.md) available, run these commands from the repository root. OpenSpec is a documentation tool for this workflow and requires no application dependencies. Replace `describe-your-change` with your change name when starting a proposal.

```sh
openspec list --specs
openspec validate --all --strict
```

Start a proposal with `openspec new change describe-your-change`. Use the generated change directory for the proposal, design, task checklist, and any required spec deltas. Run `openspec status --change describe-your-change` to see which artifacts are ready. Use `openspec instructions <artifact> --change describe-your-change` for each artifact's template. Once the change is implemented and verified, run `openspec archive describe-your-change` to apply its deltas to the baseline specs.

## Verify this checkout

From the repository root with Git, Python 3.9 or newer (`python3` if your system does not provide `python`), and Rust 1.89.0 or newer with `rustfmt` and Clippy:

```sh
python -B -m unittest discover -s tests -p 'test_*.py' -v
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
cargo test --manifest-path crates/prelogin/Cargo.toml --locked
```

The prelogin decoder command may fetch its locked dependencies on the first run; it does not contact a vault server.

The checks verify the architecture, README links, and repository license, then exercise the dependency-free Rust session gate and [native vault lifecycle](docs/vault-service.md) with synthetic values. Lock and suspend revoke pending authentication and session work, signal cooperative cancellation, and drop the owned session and search index.

Foundation and Desktop build each run on `ubuntu-24.04`, `macos-26` (Apple Silicon) and `windows-2025`. These six checks run on pushes to `main` and on pull requests against any base, including stacked branches. Opening, reopening, editing or pushing changes to a PR triggers checks. To get hosted feedback before review, open a draft PR. A feature push alone does not start these matrices. The [synthetic clipboard proof](.github/workflows/clipboard-proof.yml) keeps its own path filters and manual trigger.

For [#4](https://github.com/deephatch/deephatch/issues/4), choose **Actions → Synthetic SDK qualification → Run workflow** on protected `main`. The [manual workflow](.github/workflows/hosted-sdk.yml) tests the synthetic client library offline on all three runners and compiles private debug builds on Linux and macOS, including Quick Access on macOS. Windows skips the Unix-only native wrapper. The [verifier](dev/hosted_sdk.py) checks the SDK source and lockfiles before Cargo fetches dependencies, then rejects active Chrono or any p521 version other than 0.14.1. Record the run URL, revision and each job result. Skipped jobs provide no evidence. No vault, credentials, live sign-in, artifact upload or release is involved. This check leaves the six required jobs and the separate probe and TOTP qualification gaps unchanged.

The [Verify workflow](.github/workflows/verify.yml) tests the default fixture prelogin transport, the opt-in token transport on its own, and the opt-in read-only sync transport on Linux, macOS, and Windows. Sync enables the token feature as well. CI fetches the dependency versions in the checked-in lockfile before running the three configurations with Rust 1.89.0 and `--locked --offline`. The tests use disposable loopback TLS listeners and synthetic responses, with an unusable proxy configured. They require no account, credentials, Docker, or running Vaultwarden. The SDK probes and live sign-in are outside this coverage.

Every change needs test evidence, including documentation and configuration changes. Record it in a GitHub issue and reference that issue in every commit (`Refs #<number>`).

## Verify the native lifecycle policy

Run `cargo test --locked --offline --test vault_service` to exercise session lock, system suspend and resume, display sleep, and session-bound timeout with synthetic state. The tests cover delayed results and ownership-checked clipboard cleanup. The [desktop evidence matrix](docs/vault-service.md#desktop-evidence-for-the-release-gate) tracks the real macOS, Windows, and GNOME checks still needed for [#28](https://github.com/deephatch/deephatch/issues/28).

## Verify native read-only browsing and title search

Run `cargo test --locked --offline --test vault_browse` for offline tests based on the synthetic dataset from [#22](https://github.com/deephatch/deephatch/issues/22).

A native caller can install a validated collection through `VaultService` with the original sync permit. The list returns IDs, titles, item kinds, and opaque selections in ascending ID order. A detail request borrows the selected Secure Note text or the supported fields of a card or identity. Card fields include cardholder, brand, number, expiration month and year, and security code. Identity fields include first and last names, email, phone, company, first address line, city, state, postal code and country. Only an explicit reveal returns values to the renderer. Other item types have an explicit unsupported state and carry no type-specific data. ID matching is exact and case-sensitive. IDs must be 1–128 UTF-8 bytes and contain no whitespace or control characters. Invalid or duplicate IDs reject the collection. Duplicate titles are valid.

List and detail publication run synchronously on the native session owner. Lock and suspend drop the collection and revoke old permits. A selection requires the collection that issued it, so callers must refresh the list after replacement or re-unlock. The callbacks borrow text for their duration. A caller that copies it owns that copy and must handle its lifetime. The tests use in-memory data. The desktop preview still opens locked, and live fixture integration is gated separately.

Native title search uses an in-memory index of titles for all listed item kinds. It trims whitespace and matches a contiguous substring after lowercasing each Unicode character. Accents and composed versus decomposed forms remain distinct. Blank queries return no matches. Queries are limited to 256 UTF-8 bytes before trimming. Results use the browse selections and come in pages of up to 100 matches in ascending ID order. The caller can use the match offset to read subsequent pages when a page reports more results.

The native owner binds a search request to the current unlock and collection before any delay. Lock, suspend, and collection replacement reject earlier requests. Search queries are used only during the call and produce no telemetry. The owner releases the in-memory index on lock or suspend.

The offline browse tests also check all result pages and selection revocation on lock with 10,000 deterministic synthetic notes. To measure search latency with the same collection, run:

```sh
cargo test --locked --offline --release --test vault_browse measure_title_search_10k -- --ignored --exact --nocapture
```

The measurement reports local p50 and p95 for broad and narrow first pages, a search with no matches, and the broad last page. It times native request binding and result publication against an already installed in-memory collection. It excludes collection creation, sync, and desktop rendering. It prints only case labels and timings and imposes no timing assertions.

## Try Mac Quick Access

For [#33](https://github.com/deephatch/deephatch/issues/33), build the sample client with the optional shortcut and native power adapter. Run these commands separately on a logged-in Mac with the desktop prerequisites below.

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml --features mac-quick-access
cargo test --locked --manifest-path src-tauri/Cargo.toml --features mac-quick-access
cargo run --locked --manifest-path src-tauri/Cargo.toml --features mac-quick-access,native-demo-smoke
cargo run --locked --manifest-path src-tauri/Cargo.toml --features native-search-smoke
```

Press **Command Option K** while the app is running. A background window returns locked. In the focused window use **Command K** or **Quick Access** to focus the unlock control or clear the selection and search again. Set `DEEPHATCH_QUICK_ACCESS=command-shift-space` for the alternate shortcut or `DEEPHATCH_QUICK_ACCESS=off` for in-app access only. If the shortcut is unavailable the in-app controls continue working. Add `,mac-quick-access` to the separate local client's `native-live` feature list to enable the shortcut there. The local Mac client subscribes to native power notifications even without the shortcut feature.

The adapter observes system sleep, system wake and display sleep. It locks on system sleep and every wake. A separate Lock Screen signal, physical sleep/wake and global key delivery need manual verification. Clipboard integration remains disabled. See the [design and test boundaries](openspec/changes/quick-access/design.md).

The dedicated `native-search-smoke` process uses 10,000 synthetic titles. Run it in a focused window. Each case uses 20 warmups followed by 200 timed queries. It reports two [separate p95 measurements](openspec/changes/measure-rendered-search/design.md) in microseconds.

- **Warm IPC** measures invocation through response deserialization for 100, one and zero results. The architecture target of less than 50 ms applies here.
- **Warm render-ready** measures the input event through the first animation frame with ten, one or zero results and a layout check. Outside the timer, the smoke verifies Down and Up navigation and locks with Escape. These keyboard events stay inside the WebView.

Both series exclude startup and indexing. The second includes frame scheduling and layout. Physical display presentation and global shortcut delivery need separate verification.

### Native search observations

On Apple M3 with 24 GiB of memory and macOS 27.2.1, three consecutive runs of the initial debug benchmark without debug symbols passed keyboard focus and final lock checks. These local p95 observations are in milliseconds.

| Run | IPC 100 hits | IPC 1 hit | IPC no hits | Render-ready 10 hits | Render-ready 1 hit | Render-ready no hits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 3 | 4 | 3 | 18 | 18 | 19 |
| 2 | 3 | 5 | 4 | 36 | 21 | 19 |
| 3 | 6 | 7 | 5 | 23 | 26 | 21 |

The earlier IPC-only run on the same reference configuration measured 5, 5 and 4 ms respectively. An early startup attempt lacked document focus. After the three completed runs above, an independent attempt failed while waiting for rendered results. The original diagnostic did not identify the cause. The revised smoke checks a four-second deadline from dispatch through layout and distinguishes interruptions from result errors without retrying.

With the revised smoke, one launch stopped at the required document focus check before collecting results. A separate foreground run on the same Mac passed keyboard and lock checks. IPC p95 measured 4, 15 and 19 ms. Render-ready p95 measured 46, 18 and 18 ms. These observations do not establish reliable foreground activation.

## Run the locked desktop preview

From the repository root, with Node.js 22 or newer, Rust 1.100.1, and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/):

```sh
npm ci --ignore-scripts --no-fund --no-audit
npm run build
cargo run --manifest-path src-tauri/Cargo.toml --locked
```

The window should show **Vault locked** and **No vault is connected**. There is no sign-in, vault connection, or import in this preview; the local Vaultwarden fixture is not required to launch it. Close the window to quit. The frontend is built and packaged locally; no frontend development server is used.

The desktop crate tests a native boundary for future item reads. It checks the invoking Tauri window and WebView labels and the current packaged document. The item ID must be valid and match a selection retained by the native owner. A lock or collection replacement invalidates pending requests tied to the prior session or collection. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked` after building the frontend. The preview registers no vault command.

To test the smoke probe logic without launching a window, run `node --test tests/test_shell_smoke.cjs`. To exercise the actual WebView in a logged-in desktop session, build the packaged frontend first with `npm run build`, then run:

```sh
python3 tests/run_desktop_smoke.py
```

The runner requests a locked Cargo build with `shell-smoke` and launches only the executable Cargo reports for that build. It honors custom target directories without guessing the path. Use `--offline` after Cargo's dependencies are cached. The smoke probe allows up to five seconds for frontend initialization and requires native IPC and external navigation denials. The Desktop preview workflow runs this check on Windows with WebView2 and on Ubuntu with WebKitGTK under Xvfb and a private D-Bus session. Ubuntu also runs the same locked preview under GNOME Shell on a fresh virtual display with a private home and session bus. The [GNOME smoke](openspec/changes/gnome-shell-smoke/design.md) checks the window manager and Shell process before and after the WebView assertions. A physical desktop login, Wayland and OS session events need separate verification. macOS runtime checks run locally.

## Run the native sample vault on macOS

**Before screen sharing**, hide details and lock the vault. The sample and Local Vault windows request capture protection at creation. Screenshots and recordings can still include visible details. macOS ScreenCaptureKit can capture the window, and Linux (including GNOME) has no support through this backend. Windows support depends on the OS and capture method. [Platform limits](openspec/changes/request-window-content-protection/design.md) apply even with this setting enabled. Masking and locking are unchanged.

From the repository root with Rust 1.100.1 and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), run the opt-in demo. It packages its local frontend and loads the checked-in synthetic dataset through the native vault owner. [#25](https://github.com/deephatch/deephatch/issues/25)

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml --features native-demo
```

Choose **Unlock sample vault** to start browsing. The sample unlock needs no password. Search titles, use the arrow keys to move between results, and press **Enter** to select. Item IDs distinguish matching titles. Use **Reveal note** to see Secure Note text and **Hide note** to clear it. Select **Sample card** or **Sample identity**, then press **Tab** and **Space** to reveal the synthetic fields. Use **Hide card details** or **Hide identity details** to remove the values. Searching, selecting another item and locking also clear them. Press **Escape** or choose **Lock** to clear the view. The demo also locks on window focus loss, native session revocation, and a detected renderer timing pause. macOS sleep and wake delivery still needs verification on a physical host.

Open the [**All types** menu](openspec/changes/filter-sample-items/design.md) to narrow the offline sample to one of 22 categories. Screen readers announce it as **Filter by type**. Try **Card**, then search for `Sample`. Changing the type keeps your title search and clears the selected item and revealed details. Press **Tab** from the selector or **Down Arrow** from search to reach matching results. If the list is empty, change the search or choose **All types**.

The filter stays selected when you search, cancel or retry. Locking, opening Quick Access or successfully creating, editing or importing an item restores **All types**. The local Vaultwarden client offers title search only.

Search for **Sample login** in the offline sample. The fixed mask conceals the password. Choose **Reveal login and password** to see the example website, fictional username and password together. **Hide login and password** removes all three. The website is plain text. This example cannot sign in, autofill or open a site. The local Vaultwarden fixture still has five items and no login example.

In the offline sample, choose **+ New item** and use made-up data only. Choose from 22 categories, including Secure note, Login, Password, Card and Identity. For a card, invent four digits and the sample adds twelve leading zeros. For an identity, enter a fictional alias and the sample adds `@example.invalid`. Changing type clears the previous details. Select **Add to sample vault** to open the new item with its contents hidden. Search by title or use the item ID to distinguish duplicates. **Locking or leaving the window discards every added item and draft.** Nothing is saved to disk or sent to a server by this feature. The sample holds 25 items including the six fixtures. Titles allow 128 UTF-8 bytes and notes allow 8,192. The local Vaultwarden client remains read-only.

The [17 additional forms](openspec/changes/add-structured-samples/design.md) have two or three required fields of up to 128 UTF-8 bytes each. For example, choose **Membership** and enter a fictional organization, level and member ID. Keep sensitive details out of searchable titles. The details stay hidden until you reveal them.

**Document, Crypto Wallet, Medical Record and SSH Key accept metadata only.** Use fictional labels such as `Demo wallet` and `Practice network`. Never enter real identifiers, credentials, recovery phrases, keys or clinical information. There are no file uploads, wallet operations or SSH signing. Creating a sample does not enable transfer. Custom and unknown categories remain outside the editor.

To try **Login**, enter a site name like `garden`, a fictional username such as `garden.reader` and a made-up password. The sample displays `https://garden.example.invalid` as plain text when you reveal it. Use up to 32 lowercase ASCII letters, digits or internal hyphens for the site name. Usernames allow up to 32 ASCII letters, digits, periods, underscores or hyphens. Passwords stay masked while adding or editing and allow up to 128 UTF-8 bytes. Keep credentials out of titles, which appear in search results. Temporary Logins cannot generate one-time codes.

To try a standalone **Password**, enter a title such as `Practice locker` and a made-up password of up to 128 UTF-8 bytes. Leave credentials out of the title. The item has no website or username. Choose **Reveal password** to see the value and **Hide password** to clear it. You can edit or remove the item during this session. The migration guide lists Password as session-only. Neither sample import transfers standalone passwords.

In either the Login or Password editor, choose **Generate password**. The default **Random password** has 24 characters. Pick a length from 16 to 64 and switch digits or symbols on or off. Uppercase and lowercase letters are always included. For a **Passphrase**, choose 10 to 12 hyphenated words. Choose **Generate**, then **Regenerate** for another suggestion, **Discard** to keep the current password or **Use** to replace it in the draft. Save the item separately. The [offline generator](openspec/changes/generate-sample-password/design.md) is for practice only. It leaves the clipboard untouched.

Select an item you added this session and choose **Edit item** to see its fields. Change its title or details and choose **Save changes**. The item stays selected with its details hidden. **Cancel** discards your edits. To delete the selected item, choose **Remove…** and confirm **Remove item**. Choose **Keep editing** to go back without removing it. Removing an imported copy keeps that source row marked as added until lock. Built-in items and live accounts remain read-only.

To keep the original temporary Secure Note, choose **Edit item**, enter a different title, adjust the body if needed and choose **Save as copy**. Titles that differ only in surrounding whitespace or ASCII letter case count as the same. The copy uses a new session item and counts toward the 25-item limit. Both notes disappear on lock. This option also works on temporary notes added from the example imports.

Run `node --test tests/test_native_demo.cjs` for fake-IPC tests of the renderer. For the optional browser keyboard and accessibility tests, set `PLAYWRIGHT_MODULE` to your installed Playwright module and run `node --test tests/test_native_demo_browser.cjs`. Without that variable the browser tests skip. The offline tests use fake IPC and inspect Chromium’s accessibility tree for focus, control names, status messages, keyboard reveal and hide, and removal of revealed values on timeout. They also exercise note validation, cancellation and late replies after lock. The native smoke checks sample card and identity fields, session-only note creation and cleanup, and the local client’s empty states. VoiceOver and the packaged WebView still need a manual screen reader check.

In a logged-in macOS desktop session, run the automated packaged-window smoke as follows. It creates a temporary note, Login, Password, card and identity, checks explicit reveal and verifies that locking discards them. It exits with a fixed pass or failure result.

```sh
cargo run --locked --manifest-path src-tauri/Cargo.toml --features native-demo-smoke
```

To open the demo from Finder for private macOS development, build the ordinary native demo and wrap the resulting executable in a new app bundle.

```sh
cargo build --locked --manifest-path src-tauri/Cargo.toml --features native-demo
python3 -B dev/package_native_demo.py \
  --binary src-tauri/target/debug/deephatch-desktop \
  --destination 'target/DeepHatch Native Demo.app'
```

If you use a custom Cargo target directory, use its built executable for `--binary`. The helper requires an unused `.app` destination under the checkout's target directory. Open the resulting bundle in Finder.

Before sharing a candidate for review, run the following read-only check on its executable on the build Mac. The same check works with the Local Vault executable.

```sh
python3 -B dev/check_native_home.py 'target/DeepHatch Native Demo.app/Contents/MacOS/deephatch-desktop'
```

Exit 1 means the file contains this user’s literal home path. Review build path remapping and recheck a fresh build. Exit 2 means the check could not run. Exit 0 covers only that byte sequence in the supplied file. Other paths, encodings, compressed data and other bundle files remain unchecked.

The existing Ubuntu Desktop build job runs the native sample tests, the import host tests and the separate import wrapper tests and build. It fetches the locked Linux dependencies before running Cargo offline. The renderer controller tests run across the desktop matrix with synthetic IPC. After the [sample CI checks](openspec/changes/offline-sample-ci/design.md), the Ubuntu job runs a separate [fictional archive smoke](openspec/changes/verify-hosted-archive/design.md) in a private GNOME Shell on Xvfb. It requires native readback of both same-title notes and a complete fictional Login, lock cleanup and focus loss. Real desktop sessions still need separate checks.

## Preview a synthetic import in the sample vault

This separate debug build includes two seven-row previews and a five-row fictional 1PUX ZIP archive. It opens no personal exports and makes no server writes. Use the same prerequisites as the native sample.

```sh
cargo run --locked --manifest-path src-tauri/sample-import/Cargo.toml --features sample-import
```

1. Unlock the sample vault and choose **Import sample**. For the two seven-row examples, switch between 1Password 1PUX and Bitwarden JSON. Adding any item invalidates a pending preview. Each of these two previews shows seven numbered rows with item types, proposed actions and omissions. Titles and field values stay hidden.
2. Open **Migration guide** from either preview. Choose any of the 22 [1Password categories](https://support.1password.com/item-categories/), Custom category or Unknown category. Check what the sample can display or create and what needs separate handling. Choose **Reveal example** to see fictional fields for the selected category. **Hide example** or a category change masks them again. Unknown category stays unclassified and has no example. These examples are read-only illustrations. They add nothing to the vault, transfer no data and cannot authenticate or open files. Tab to the details and scroll through all six migration checks. **Back to preview** keeps the selected source and adds nothing.
3. Check one or more eligible rows, or choose **Select all eligible**. Use **Clear selection** to start over. Check the count and choose **Add selected**. Each source offers a Secure Note, a card, an identity and a Login. Row 7 is a complete fictional Login. The earlier Login still needs review and stays out of the vault along with the other two omitted rows. The first selected copy in preview order opens with its details hidden. Search for it by title and use the reveal button to inspect its details.
4. For a possible title match, check **Keep both** on that row, then select it individually. **Select non-matches** skips these rows. **Add selected** creates separate copies and leaves all originals intact.
5. Choose **Review import** to see **Last import**. It counts every row for the source you just used. **Added now** covers the latest selection. **Added earlier this session** includes copies you later removed. **Not selected** means a row was available but skipped. **Blocked** explains what could not transfer. Choose **Close** to return to the vault with details hidden. Escape locks the vault.
6. Reopen **Import sample** to add remaining rows. You can add each numbered row once per source per unlock. Lock or leave the window to discard the copies and restore the six original items on the next unlock.

For the separate [fictional archive rehearsal](openspec/changes/stage-archive-session/design.md), choose **1PUX · Fictional archive** in **Sample source**. This builds a small ZIP in memory. Rows 1 and 2 have the same title. Row 3 is archived and blocked. Use the arrow keys to select row 2, then choose **Add selected**. The copy opens masked. Reveal it to check the south route. Reopen this source, check **Keep both** and select row 1 to try the north route. Search for `Fictional travel plan` to inspect both copies. **Close** cancels a pending selection. Locking clears both copies. There is no file picker or persistent import in this flow.

For the [fictional Login rehearsal](openspec/changes/stage-archive-login/design.md), select row 4 in the same archive. Row 5 stays blocked because it includes password history. Choose **Add selected** and check that the Login opens masked. **Reveal login and password** shows the inert website and both fictional fields as text. **Review import** hides the fields and accounts for all five archive rows. Escape locks the sample and discards temporary items. This demonstration does not authenticate to any site or accept a real archive.

The [last import summary](openspec/changes/review-import-receipt/design.md) shows types and omission warnings without titles, IDs or field values. It stays in memory only. A new confirmation, changes to your items or locking clears it. If the result is unclear, reopen the same source preview and check which rows were added before selecting anything else.

To try [title matching](openspec/changes/review-sample-title-matches/design.md), create a temporary note titled `1PASSWORD SAMPLE CARD` before previewing 1Password. Row 5 will warn about the matching card title even though the item types differ. The check compares whole titles across the current sample vault, trims surrounding whitespace and ignores ASCII letter case. Internal spacing, accents and non-ASCII letter case still matter. A match does not prove the items contain the same data.

Look for [migration warnings](openspec/changes/preview-credential-warnings/design.md) on the blocked Login rows. The 1Password example flags a passkey and a counter-based code (HOTP) on row 2. The Bitwarden example flags a passkey and a time-based code (TOTP) on row 1. These fictional markers illustrate what to review. Neither row can be added. Keep the original authenticator available. For HOTP, check the service’s migration instructions before generating any code because doing so can advance the counter.

The sample Login copies only a title, example website, fictional username and password. No one-time codes, seeds or passkeys transfer. Even in the optional code demo, only the built-in **Sample login** offers **Reveal code**.

Keep your original sign-in methods until you have verified replacements. A desktop 1PUX cannot establish passkey access. Use [supported mobile Credential Exchange](https://support.1password.com/export/) or register a replacement passkey at the service and test it. Verify fresh one-time codes separately. The [category guide design](openspec/changes/import-category-coverage/design.md) describes the evidence and limits.

Both examples share the 25-item limit with manually created items. If any selected row fails validation or the entire selection does not fit, [the batch](openspec/changes/import-selected-rows/design.md) adds nothing. Reopen the preview and choose fewer rows. The default desktop, ordinary sample and local Vaultwarden client do not offer import. The [typed import design](openspec/changes/import-example-fields/design.md) describes the accepted fixture shapes and limits. Run these checks from the repository root. The last command requires a logged-in graphical session.

```sh
cargo run --locked --manifest-path crates/import-preview/Cargo.toml --example sample_preview
cargo test --locked --manifest-path src-tauri/Cargo.toml --features sample-import-host
cargo run --locked --manifest-path src-tauri/sample-import/Cargo.toml --features sample-import-smoke
```

## Try a synthetic one-time code

This private debug build includes the sample import examples. It uses a predictable public test vector and cannot protect an account. It accepts no seed or real credentials. The separate SDK graph retains the [chrono advisory](KNOWN_ISSUES.md). Keep this developer build out of app bundles and releases.

```sh
cargo run --locked --manifest-path src-tauri/sample-otp/Cargo.toml --features sample-otp
```

Unlock the sample vault, select **Sample login** and choose **Reveal code**. The six digits expire on the next 30-second boundary. Choose **Hide code** to clear them sooner. Search, selection changes and lock also clear the display. Revealing the code hides the other Login fields. There is no automatic renewal, clipboard action or counter-based HOTP support.

Run the tests below from the repository root. The last command opens a native window and requires a focused graphical session.

```sh
cargo test --locked --manifest-path crates/synthetic-totp/Cargo.toml --features synthetic-totp
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib --features sample-otp-host
cargo test --locked --manifest-path src-tauri/sample-otp/Cargo.toml --features sample-otp
cargo run --locked --manifest-path src-tauri/sample-otp/Cargo.toml --features sample-otp-smoke
```

## Try the local Vaultwarden client on macOS

The [read-only synced Login proof](openspec/changes/read-synced-login/design.md) uses a separate opt-in build and an extended synthetic dataset. It does not add Logins to the default fixture.

Use the standard **DeepHatch Local Vault** build only with the five-item synthetic fixture from [#22](https://github.com/deephatch/deephatch/issues/22). This separate debug build links the pinned Bitwarden SDK under the [development exception](KNOWN_ISSUES.md). It has no server picker and no write commands. Never enter a personal password. To explore without configuring a server, [use the sample vault](#run-the-native-sample-vault-on-macos).

For a clean development environment, follow the [multi-item setup and ownership checks](openspec/changes/plan-live-synthetic-vault-seeding/design.md). The setup command creates disposable state and requires a bounded registration window. The new tooling intentionally refuses to reset an older unmarked pilot.

The [private file checks](openspec/changes/verify-private-fixture-files/design.md) reject symlinks, hardlinked files and shared fixture directories. Keep the DeepHatch state directory, fixture and TLS directories private to your user. If a check fails, review the setup above. Do not bypass certificate validation or change permissions on unfamiliar files.

1. Check that the isolated multi-item fixture is running on `https://127.0.0.1:18281` with registration disabled. The one-note fixture on port 18280 cannot substitute for it. The client reads only the dedicated CA from `~/.local/state/deephatch/vaultwarden-multi/tls/ca.crt`.
2. Run the command below on the development Mac. Enter the disposable account password in the window. The normal build requires password entry on each unlock.
3. Search for **Shared** and select each of the two results with the arrow keys and **Enter**. Choose **Reveal note** to compare the bodies. Clear the search to see the Unicode note, card and identity. Choose **Reveal card details** or **Reveal identity details**. The local fixture returns no supported fields for these records. Open [DeepHatch Native Demo](#run-the-native-sample-vault-on-macos) separately for filled examples. Local Vault never fills missing details from the demo. If the app says it couldn’t reveal the details, try the reveal again.
4. Press **Escape** or switch away from the window. Unlock again to fetch a fresh copy. If sign-in fails, check the fixture and its dedicated CA before retrying. There is no offline fallback.

```sh
cargo run --locked --manifest-path src-tauri/native-live/Cargo.toml --features native-live
```

The local development client locks after **5 minutes** without a successful search, selection or reveal. Reading a note or leaving it visible does not reset the timer. Sign-in expires after 30 seconds. A late result cannot reopen the vault, and another sign-in must wait for that worker to finish. On Mac the client also checks application activation and window focus. Native system sleep and every wake notification revoke access, including during sign-in. Display sleep alone is distinct. [Notification delivery and its limits](openspec/changes/observe-local-mac-power/design.md) require physical verification. These checks cannot guarantee immediate detection of Lock Screen. Lock explicitly before stepping away. See [session limits and verification](openspec/changes/local-session-guard/design.md).

Use Rust 1.100.1 and the same Tauri prerequisites as the sample. To run the independent read-only verification from a prepared development Mac, use the following command. It checks rejection of a wrong password before authenticating, comparing each manifest entry by detail and testing stale access after lock. It requires the private fixture files and does not provision an account.

```sh
DEEPHATCH_RUN_LIVE_MULTI=1 cargo test --locked --manifest-path crates/synthetic-client/Cargo.toml --features live-synthetic-collection --test live_multi -- --ignored --exact live_multi_roundtrip
```

For the separate developer smoke test use `native-live-smoke` in place of `native-live`. The smoke harness reads the disposable password file in Rust and uses a four-second idle deadline to exercise automatic lock and fresh sign-in. The ordinary app cannot use this shortcut. Keep this build out of app bundles. Keep private state outside the repository, and never paste credentials into issue reports or command arguments.

After building the ordinary executable with `native-live`, wrap it locally with the helper below. It refuses a smoke executable and an existing destination.

```sh
python3 -B dev/package_native_demo.py --live \
  --binary src-tauri/native-live/target/debug/deephatch-native-live \
  --destination 'target/DeepHatch Local Vault.app'
```

## Local Vaultwarden fixture

For development only. Use Docker Compose v2 or later and OpenSSL on macOS or Linux. The [fixture definition](dev/vaultwarden/compose.json) pins Vaultwarden and publishes HTTPS only at `127.0.0.1:18280`. It uses dedicated Docker volumes and a separate bridge network. Do not put real vault data in it.

```sh
sh dev/vaultwarden/stage-tls.sh
docker compose -f dev/vaultwarden/compose.json up -d --wait
curl --disable --fail --silent --show-error \
  --cacert "$HOME/.local/state/deephatch/vaultwarden/tls/ca.crt" \
  https://127.0.0.1:18280/api/config
```

The CA is for this fixture only. Do not install it system-wide or bypass certificate verification. The committed configuration disables sign-up, invitations, and admin access. Stop the fixture without deleting its data with `docker compose -f dev/vaultwarden/compose.json down`.

### Verify the native fixture prelogin

With the synthetic round-trip account from [fixture qualification](https://github.com/deephatch/deephatch/issues/8#issuecomment-7568277548) present, run:

```sh
cargo test --manifest-path crates/fixture-prelogin/Cargo.toml --locked
cargo run --manifest-path crates/fixture-prelogin/Cargo.toml --locked --example fixture_prelogin_smoke -- \
  "$HOME/.local/state/deephatch/vaultwarden/tls/ca.crt"
```

The tests use disposable loopback TLS servers, not the standing Vaultwarden fixture. The smoke example uses the standing fixture and prints only a fixed success message or categorized error. It requests metadata for the fixed synthetic account, submits no password, trusts only the supplied fixture CA for the request, and rejects redirects, proxies, and oversized or non-JSON replies. The five-second request deadline, 16 KiB response-header cap, and 8 KiB response-body cap apply before the existing KDF decoder. No sign-in, decryption, or desktop linkage is added. The isolated Rust crate needs a supported native C build toolchain for AWS-LC.

## Offline password-login response validation

Run `cargo test --manifest-path crates/prelogin/Cargo.toml --locked --features vaultwarden-loopback-login-fixture --test fixture_login` to exercise the synthetic password-login response validator. No server or credentials are needed. The new feature does not activate through the existing prelogin fixture or the desktop preview.

The validator checks only the [pinned Vaultwarden 1.37.5 response shape](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/identity.rs#L534-L595) for the designated loopback endpoint and account. It requires a previously validated fixture prelogin, independently validates the nested KDF, and compares the raw salt and KDF exactly. It rejects unknown and duplicate fields, conflict with legacy aliases, unsupported password states, and bodies over 16 KiB. It returns only validated KDF, salt, and a bounded encrypted key envelope. Token and account-key fields are not returned; neither parser temporaries nor the caller’s buffer are securely erased. The validator tests use dummy envelopes. A passing test is not authentication, token or MAC verification, key decryption, or evidence of live sign-in. Future transport must bind the prelogin and token response to the same attempt and enforce its own TLS, HTTP and streaming limits. Full SDK qualification stays open in [#4](https://github.com/deephatch/deephatch/issues/4).

## Verify the synthetic token transport

```sh
cargo test --manifest-path crates/fixture-prelogin/Cargo.toml --locked --offline --features vaultwarden-loopback-token-fixture
```

Fetch locked dependencies first if they are not cached. This opt-in test uses disposable loopback TLS servers and dummy derived values only. It neither starts nor connects to the standing Vaultwarden instance. Each attempt fetches its own bounded prelogin and uses the same fixed origin, fixture-only trust, and validated parameters for one token exchange. Failed prelogin never reaches derivation; an attempt expires after 30 seconds and is consumed by exchange, successful or not. An expired or failed derivation sends no token request. Each request is bounded to no more than five seconds, with separate 8 KiB prelogin and 16 KiB token response caps. No raw password enters the transport and no bearer or refresh token is returned. Owned derived, form, and token-response buffers are zeroized on drop; copies in TLS, HTTP, and JSON processing are not covered. This is not live sign-in, token validation, decryption, or vault access. The default transport and desktop preview do not enable it.

## Verify the synthetic read-only sync transport

```sh
cargo test --manifest-path crates/fixture-prelogin/Cargo.toml --locked --offline --features vaultwarden-loopback-sync-fixture
```

This opt-in test uses disposable loopback TLS servers, not the standing fixture. It exercises one `GET /api/sync?excludeDomains=true` after a verified prelogin and token exchange for the fixed synthetic account. Only the encrypted note, optional encrypted item key, and previously validated unlock material leave the transport. Sync metadata cannot supply unlock keys. The fixture profile must contain one active personal Secure Note; vault states outside that subset are rejected. The 64 KiB sync body cap and the original attempt deadline still apply. Application-owned bearer buffers are zeroized; copies in HTTP, TLS, and JSON processing are outside that guarantee. This does not verify live sign-in, decrypt vault contents, or revoke a server token. The default transport and desktop do not enable it.

## Offline SDK development probe

Development only under the [#4](https://github.com/deephatch/deephatch/issues/4) SDK exception in [known issues](KNOWN_ISSUES.md). `crates/sdk-development-probe` is a standalone test-only package that exercises the [DeepHatch fork of the Bitwarden SDK](https://github.com/deephatch/sdk-internal/commit/578f543ffa90d7bab18e6c3822fd361d541c10fc) pinned to `578f543ffa90d7bab18e6c3822fd361d541c10fc` against the reviewed prelogin decoder. It never signs in to a server, uses only synthetic data, and is not linked by the desktop preview, the prelogin crate, or any default workflow. Its ordinary build graph has no dependencies at all; the SDK, the decoder fixture, and the existing core enter only as dev-dependencies of one test target gated behind the off-by-default `sdk-development-probe` feature.

```sh
# The ordinary build graph: this must print only the probe package itself.
cargo tree --manifest-path crates/sdk-development-probe/Cargo.toml --locked -e normal,build

# Without the feature, no test target qualifies and nothing is compiled.
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --offline

# Opt in: first run fetches the pinned SDK source and locked dependencies.
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --features sdk-development-probe

# After the first fetch, rerun without Cargo fetching dependencies:
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --offline \
  --features sdk-development-probe
```

The [fork review](openspec/changes/pin-sdk-time-fork/design.md) covers the changes from upstream `3523f624a9a24591748b4affb28a9c77963ce9b1`. The fork uses Jiff for native logging and cached timestamps. Active dependency checks still find Chrono in the development probe and OTP configurations. The SDK-free default desktop stays separate.

The SDK packages require Rust 1.94.0 or newer. Use Rust 1.100.1 for the development instructions on macOS ARM64. Cargo's `--offline` mode prevents dependency fetching; it does not sandbox the test process. The earlier upstream-based macOS test binary was also run separately with networking denied by the host.

The probe exercises KDF and raw-salt agreement, SDK unwrap and read-only decryption of one synthetic note, and denial of stale access after lock. It also confirms a wrong password or a bad envelope never unlocks the test session. Use the checked-in lockfile. The SDK revision includes the [upstream p521 update](https://github.com/bitwarden/sdk-internal/pull/2020) to 0.14.1.

The collection tests encrypt the three Secure Notes in the checked-in dataset in memory. The SDK decrypts the titles and bodies for a native `BrowseCollection`. The tests select distinct notes with the same title, preserve Unicode in search and detail, and verify that lock revokes access. Wrong passwords, unreadable notes and duplicate IDs prevent an unlock from completing. [#23](https://github.com/deephatch/deephatch/issues/23) · [Synthetic dataset](dev/vaultwarden/synthetic-dataset.json)

Run just the collection tests after fetching the locked dependencies.

```sh
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --offline \
  --features sdk-development-probe --test offline_sdk_probe collection_tests
```

This proof covers the narrow offline SDK handoff. It does not exercise sign-in, token validation, UI or secure erasure. The opt-in graph still includes unmaintained `chrono` 0.4.45 ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543)). See [KNOWN_ISSUES.md](KNOWN_ISSUES.md) for the development exception. Keep this probe out of the default jobs and production manifests.

### Check HOTP field preservation offline

With the pinned SDK dependencies cached, run the [synthetic storage check](openspec/changes/probe-hotp-storage/design.md).

```sh
cargo test --manifest-path crates/sdk-development-probe/Cargo.toml --locked --offline --features sdk-development-probe --test offline_sdk_probe hotp_tests
```

The probe encrypts and decrypts a fictional HOTP marker in `Login.totp` before and after changing only the username. It checks every byte, including leading zeros and counter digits beyond JavaScript’s safe integer range. It rejects changed, missing and undecryptable fields without displaying their contents.

The marker contains an unusable secret placeholder. This test provides no counter authority and exercises no code generation, counter advancement, service sync or import. HOTP remains unsupported.

### Check an editor save with the SDK

With the pinned development dependencies cached, run the [offline editor check](openspec/changes/check-note-editor-sdk/design.md).

```sh
cargo test --offline --locked -j 1 --manifest-path crates/sdk-development-probe/Cargo.toml --features sdk-development-probe --test offline_sdk_probe note_tests::editor_tests
```

The native Rust editor edits one of two fictional Secure Notes with the same title. The probe replaces only the encrypted body and compares a separate item read with the full two-note inventory after acknowledgement. A missing or inconsistent read leaves the save unresolved. The evidence and storage are synthetic. This check grants no write permission and exercises no network, application UI or server.

### Verify an encrypted Secure Note copy after restart

With the same pinned SDK dependencies cached, run this offline test.

```sh
cargo test --offline --locked --manifest-path crates/sdk-development-probe/Cargo.toml --features sdk-development-probe --test offline_sdk_probe note_tests::copy_tests
```

The parent creates an encrypted fictional note. A child saves a copy with the same Unicode title and a distinct item key, then exits after simulated acknowledgement loss. Two fresh readers verify both records. The harness invokes the ignored child test itself. Only ciphertext goes into the temporary directory. The synthetic wrapping key reaches each child through a private stdin pipe.

This [developer exercise](openspec/changes/check-encrypted-note-copy/design.md) does not enable persistent client storage, server writes or recovery after the parent loses the key.

## Check the macOS passkey provider API offline

On macOS 15 or later with a Swift 6 toolchain and macOS 15 or newer SDK, run this command from the repository root.

```sh
sh dev/passkey-provider/check.sh
```

This developer check typechecks a subclass of Apple’s [ASCredentialProviderViewController](https://developer.apple.com/documentation/authenticationservices/ascredentialproviderviewcontroller). A separate command-line test uses synthetic request kinds to check registration, assertion and list routing, cancellation and invalidation after a simulated lock. It never starts the controller or returns a credential.

The check needs no signing identity or developer account. It does not register an extension, configure AutoFill, access a vault or test sign-in. [Provider integration remains disabled](openspec/changes/check-macos-provider-api/design.md).

## Run the live synthetic SDK proof on macOS

The [#16 developer probe](https://github.com/deephatch/deephatch/issues/16) uses only the dedicated loopback fixture described above, already provisioned with the single synthetic round-trip account and one Secure Note. It requires the fixture's private local `roundtrip-password` file and public CA under `$HOME/.local/state/deephatch/vaultwarden`; the command does not take the password, a server URL or an account as arguments. Do not substitute real data or credentials, and do not start or change registrations to make this check pass. Run from the repository root with Rust 1.100.1 (verified on macOS ARM64), after fetching locked dependencies if necessary:

```sh
DEEPHATCH_RUN_LIVE_SYNTHETIC_FIXTURE=1 cargo test --manifest-path crates/sdk-live-fixture-probe/Cargo.toml --locked --offline --features live-synthetic-fixture-probe --test native_fixture_note -- --ignored --exact live_synthetic_sign_in_read_one_note_then_lock --nocapture
```

Cargo's `--offline` only prevents dependency fetches. The live test requires the ignored-test selection and the environment opt-in to contact the dedicated loopback server. The known-wrong password must receive HTTP 400 at the token endpoint with the credential rejection message and fields from the pinned Vaultwarden implementation. The transport caps the accepted rejection JSON at 1 KiB and applies the same TLS, deadline, and response validation as the success path. The test then signs in with the correct password, performs one read-only sync, decrypts a nonempty synthetic note through the SDK, and verifies that local lock denies the prior native session permit. Output is limited to a fixed result or categorized failure. [Vaultwarden password login](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/identity.rs#L345-L397) · [Vaultwarden error fields](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/error.rs#L209-L238)

Preserve the test-only target's checked-in lock. Remaining SDK findings are tracked in [#4](https://github.com/deephatch/deephatch/issues/4).

## Test the offline SDK sync collection

The separate offline test target builds a synthetic sync document from the checked-in dataset in memory. It validates the designated loopback account's wire shape and the synthetic token response's unlock material, then uses the pinned SDK to decrypt item titles, Secure Note bodies and supported Card and Identity fields. The test verifies native browse and title search, distinct selection for duplicate titles, Unicode, and revocation after lock. For [#25](https://github.com/deephatch/deephatch/issues/25), an independent set of six Card and ten Identity values exercises the same selected-item reveal code the native host uses to build its JSON response. The test also checks missing, null and encrypted-empty values without filling in examples. It runs headlessly and does not exercise Tauri IPC, render a WebView or verify populated live records. [#22](https://github.com/deephatch/deephatch/issues/22) · [#23](https://github.com/deephatch/deephatch/issues/23)

Run with the same toolchain and cached locked dependencies as the live probe.

```sh
cargo test --manifest-path crates/sdk-live-fixture-probe/Cargo.toml --locked --offline \
  --features offline-synthetic-collection-probe --test offline_fixture_collection
cargo test --manifest-path crates/fixture-prelogin/Cargo.toml --locked --offline \
  --features vaultwarden-offline-multi-sync-fixture sync::tests::multi
```

Both commands run without a server or local credentials. The offline wire projection accepts 1–32 personal active items within a 64 KiB sync document. Item IDs must be distinct and use 1–128 ASCII letters, digits, hyphens, or underscores. Invalid or unsupported account or item state, unknown item kinds, and failures in any selected encrypted field reject the whole collection. The offline fixture exercises the SDK-to-native handoff using simulated responses.

## Test the offline synthetic vault dataset

The [dataset manifest](dev/vaultwarden/synthetic-dataset.json) has three Secure Notes, including two with the same title and one with a Unicode title and body. The card and identity entries contain only summary metadata. The native offline demo supplies [separate synthetic fields](dev/vaultwarden/demo-details.json) for these entries.

```sh
python3 -B -m unittest discover -s tests -p test_synthetic_vault_dataset.py -v
```

Run from the repository root. Each loader call reads the checked-in manifest into a fresh in-memory snapshot. The manifest IDs are stable fixture keys so tests can select a specific item after reordering or when titles match. Errors use fixed messages without item data or input paths. Native browse tests cover the in-memory dataset, and the opt-in SDK probe covers its Secure Notes. The [separate local Vaultwarden client](#try-the-local-vaultwarden-client-on-macos) reads a seeded multi-item fixture by server-issued IDs. [#22](https://github.com/deephatch/deephatch/issues/22)

The [offline synthetic vault browser](dev/vault-browser/README.md) bundles this manifest into a standalone HTML demo that opens directly in a browser.

## Test the offline 1PUX inventory preview

[Issue #7](https://github.com/deephatch/deephatch/issues/7) tracks import preview and eventual crash-safe import. The isolated inventory tool accepts a bounded subset of version 3 archives. Its behavior has been tested with synthetic fixtures only. Run its synthetic fixtures from the repository root after fetching the locked dependencies:

```sh
cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline
```

### Rehearse native Secure Note staging

Run `cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline --test stage` from the repository root. The tests build fictional archives in memory, select one personal Secure Note by account, vault and item IDs, approve the exact bytes and check both title and body without printing them. They also exercise cancellation, duplicate titles, stale input and unsupported records.

The [native rehearsal API](openspec/changes/stage-fictional-note/design.md) is for synthetic tests only. No selection or plaintext staging is available in the inventory command or file picker. The opt-in desktop sample uses only its own built-in archive and saves no records.

### Rehearse a local inventory

Build once and try the built-in sample first. Expect seven items, six needing review and zero migrated.

```sh
cargo build --manifest-path crates/import-preview/Cargo.toml --locked --offline --bin onepux-inventory
crates/import-preview/target/debug/onepux-inventory --sample
```

A 1PUX export contains **unencrypted secrets**. Keep it local, outside source control and synced folders. Never upload it to chat, a ticket or a test runner. Keep your original 1Password vault. Only the owner should select a local archive for a private rehearsal. With a local shell variable `archive` pointing to that file, run the built binary directly. The shell handles the path and may expose it in history or shell errors. Avoid session recording and shell tracing.

```sh
crates/import-preview/target/debug/onepux-inventory --stdin < "$archive"
```

Supply a dedicated stream for one archive only. The inventory buffer passes at most 8 MiB plus one overflow byte to the planner. Rust may read ahead from the underlying stream, so do not append other data.

The tool reads one archive into memory, without extracting files, contacting services or writing to a vault. It leaves the export untouched and cannot guarantee erasure of memory or system copies. Keep even aggregate results private. A successful run prints one JSON object, with counts covering the entire accepted archive.

- `accounts`, `vaults` and `items` count source records. Each item belongs to one category in `categories` and one of `active_items`, `archived_items` or `trashed_items`. A trash flag takes precedence.
- `archive_files` counts direct file entries. `unreferenced_file_entries` counts those without a recognized path reference.
- `candidate_fields` counts provisional field matches by kind. `findings` counts occurrences of each review code, which can overlap or repeat. `items_needing_review` counts distinct items with findings. A zero count cannot prove that a field or credential type is absent or usable.
- `migrated_items` is always zero. No passwords, passkeys, OTPs or other data are transferred or verified.

Exit 2 means incorrect arguments, 3 a reported safety limit, 4 an invalid or unsupported archive and 5 an input, output or processing failure. Exit 6 means no items were recognized. A genuinely empty export and records outside the supported structure can look identical. No JSON is printed in this case. Check your source and export before continuing. Even on success, compare the total with your source because the preview cannot detect every unsupported layout. Discard output on failure. The command accepts no filenames or additional arguments.

The inventory follows `accounts → vaults → items`. If it finds at least one item there and also encounters a nonempty `accounts`, `vaults` or `items` array at the wrong level directly on the export, account, vault or item, it rejects the mixed layout with exit 4. Duplicate hierarchy keys also fail validation. These checks do not search inside unrelated metadata.

### Library preview and limits

Call `preview_1pux` for counts of accounts, vaults, source categories, item states and selected field classes. Its file count covers direct entries under `files/`. Call `review_1pux` for the same inventory and the first 128 items flagged for special state, unclassified category, password history, section fields or a file reference.

For [issue #31](https://github.com/deephatch/deephatch/issues/31), call `plan_1pux` with a synthetic archive already in memory. The report includes the inventory, field candidate and loss counts for the whole input, and up to 128 rows. Rows with findings get priority, and the selected rows appear in source order. `omitted` counts additional rows. Use `item.candidates.iter()` to list recognized source shapes and `item.losses.iter()` to list findings. Each loss code exposes fixed follow-up text through `action()`. Rows use one-based positions within the specific input.

The fixture rules recognize title and note text on active Logins and Secure Notes, plus unique text username and password designations on Logins. Other categories and non-active items are flagged. Extra fields, ambiguous or malformed recognized fields, password history, and synthetic SSH key and passkey section markers receive review codes. For the synthetic `file` object and `attachments` arrays, a reference is matched by its exact direct `files/` path. The report distinguishes present, missing and unresolved references, counts ZIP entries with no matched reference, and flags document metadata for review.

Each displayed row with candidates proposes a Login or Secure Note in `item.target`. Use `FieldCandidate::destination_path()` for the fixed field path. The preview never reveals the values. Synthetic login records accept a single compatible `type` or `fieldType` hint. A conflicting hint, repeated metadata or malformed field requires review. Concealed section values stay unmapped, with a separate warning against copying them into visible text. Section labels and grouping require review even on otherwise empty sections. These findings can overlap.

The report contains fixed codes, counts and positions. The plan flags active items without candidate fields and counts all items needing review, including those omitted from the rows. It streams each synthetic attachment through bounded expansion and ZIP CRC checks without extracting it. The lighter `preview_1pux` and `review_1pux` paths inspect attachment metadata only. Proposed destination mappings, attachment contents and transfer await round-trip verification. The crate operates in memory and performs zero vault writes. Use synthetic fixtures for development and tests.

The accepted subset is Stored or Deflate ZIP with exact `export.attributes`, `export.data`, and optional `files/` and direct children. Bounds: 8 MiB input, 128 entries, 256-byte entry names, 8 MiB per declared entry, 24 MiB declared expanded total, 200:1 declared per-entry ratio, 64 KiB attributes and 2 MiB data observed/declared JSON caps, and JSON nesting depth 32. Unsupported shapes or ambiguous archive entries are rejected without returning data.

This section also includes a synthetic in-memory model of how an import could resume after an ambiguous create. The integration tests cover adopting a confirmed item without a second create, waiting while a previous attempt could still commit, and recording a new attempt only after authoritative terminal-no-commit evidence for the previous one. The completion report distinguishes an unresolved item, a pending attachment, an attachment intent with an unresolved outcome, and a completed item with no attachments. Attachment work becomes eligible once the journal records the parent identity. The attachment simulator binds each observation to the plan, destination, item, parent and attempt. An ambiguous upload waits for confirmation or definitive evidence that it was never stored. A missing response alone cannot authorize another upload. The [restart proof for issue #32](https://github.com/deephatch/deephatch/issues/32) also runs the model in separate child processes. It exits after simulated create acceptance and again after simulated attachment storage, before either acknowledgement. Fresh processes recover from fixed test markers in a temporary directory. The test checks for exactly one create and one upload and holds on missing or inconsistent evidence. Only the subprocess entry point is marked ignored and the supervisor invokes it automatically. This exercises process exit with simulated observations. Production storage durability, power loss and real server behavior remain unverified.

```sh
cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline --test resume_model
```

## Clipboard cleanup policy

The native core has a tested clipboard expiry policy, but the locked preview does not read, write, or clear the system clipboard. For a write with a verified ownership token, the policy defaults to 20 seconds and also accepts a lock or suspend event from a future native caller. It can request only a conditional clear: the platform must compare the ownership token and clear within one operation or exclusion scope. Identical text, a privacy hint, or a separate read-before-clear check does not establish ownership. An unavailable or unverified backend leaves the clipboard untouched; there is no unconditional fallback.

Run `cargo test --locked --offline --test clipboard_expiry` for the synthetic clock and race tests. No native backend is wired. If an already-copied entry cannot be cleared safely, this policy may leave it on the clipboard; it does not promise erasure. Before enabling auto-clear on a platform, verify its native ownership checks, lock/suspend wiring, and advisory history markers, including GNOME compositor limitations.

## License

DeepHatch is licensed under the GNU General Public License, version 3 only: [GPL-3.0-only](LICENSE).

The optional Mac power observer uses a [modified copy of nsworkspace 0.2.0](vendor/nsworkspace-0.2.0/README.md) under its [upstream MIT license](vendor/nsworkspace-0.2.0/LICENSE).
