# Native vault lifecycle

`VaultService` starts locked and owns the active session, its in-memory search index, and the clipboard expiry policy. A serialized native owner runs transitions and commits effects. Workers can authenticate, sync, search, retrieve items, or prepare clipboard values outside that owner, then return their results to it. Sensitive inputs and completions stay native. The preview has no vault commands or operating-system event wiring.

## Operation generations

1. Begin authentication on the owner. Each attempt has its own identity and cancellation signal. Only that service's current attempt can install an authenticated session. Failure retires the attempt and allows a retry. A successful attempt retires its signal and creates a separate session generation.
2. Authorize the native caller, then obtain a permit for its work. The permit and its read-only cancellation signal follow the operation through completion. Work can poll the signal at cancellation points. Looking up a new permit for an already-started operation would lose its generation.
3. Return the result and its original permit to the owner. Commit a synced search index with `complete_sync`, publish search or item results with `publish`, and perform clipboard writes with `publish_clipboard`. These methods recheck the original generation immediately before mutating state or invoking the synchronous publisher. If publication is deferred further, recheck on the owner when the actual effect is ready. Serialize platform effects and lifecycle notifications with those checks. A future UI integration must also order result delivery and lock notifications so delayed rendering cannot restore a locked view.
4. When the owner applies a locking transition, it invalidates the generation, signals cancellation, drops its session and index, and runs ownership-conditioned clipboard cleanup. It uses the same clipboard and ownership-token domain for writing, scheduling expiry, and clearing. A subsequent unlock starts with a fresh identity and an empty index. The previous attempt, permit, and timer cannot affect the new session.

For title search over a `BrowseCollection`, use `begin_title_search` and `publish_title_search` on the owner. The request captures the original session permit and collection identity. The owner checks both before matching titles and synchronously publishing borrowed summaries. A resync that replaces the collection invalidates these requests even within the same unlock.

Workers may finish after cancellation. Their rejected results are dropped on the owner; cancellation cannot force a blocked operation to stop. Session destruction releases the service's owned values. Copies taken by native workers, memory erasure, data already delivered to a consumer, entries captured by clipboard history, and remote session revocation are outside that guarantee. Clipboard cleanup is best effort and relies on the backend proving ownership within the clear operation. A native owner shutting down the service should run `lock` with its backend before dropping it. Dropping the service alone signals cancellation and releases owned state.

## Native lifecycle events

Call `VaultService::on_native_event` on the same owner that accepts authentication and publishes results. Supply classified events from trusted native sources and the same clipboard backend used for writes. A caller implementing an explicit vault lock can still call `lock` directly.

| Event | Policy |
| --- | --- |
| OS session lock | Lock the vault and attempt conditional clipboard cleanup. |
| System suspend | Apply the same lock before sleep when the OS delivers the notification in time. |
| System resume | Apply the lock on every system resume, including delayed and duplicate notifications. A missed suspend still results in a lock on resume. Require fresh vault authentication even if the user just unlocked the vault. |
| Display sleep | Leave the session, pending work, and independent timers alone. Process any separate OS lock, suspend, or vault timeout normally. |
| Vault timeout | Apply the same lock only if the original permit is current. The trusted scheduler checks the active deadline before dispatching and carries the permit captured when it scheduled the timer. A stale or foreign permit leaves the current state and clipboard alone. |

Run `cargo test --locked --offline --test vault_service` for deterministic tests with synthetic state, cancellation signals, delayed completions, and a fake clipboard. The desktop preview has no event adapters, vault timer, or live cleanup path. Real notification delivery, renderer cleanup, and platform clipboard cleanup remain open on macOS, Windows, and GNOME under [#28](https://github.com/deephatch/deephatch/issues/28).

For a private **fictional Windows sample** only, run `npm run build` from the repository root, then `cargo run --manifest-path dev/windows-session/Cargo.toml --locked --features sample --bin windows-sample` in an unlocked interactive Windows 10 or 11 session. Use fictional entries only. Lock, suspend and resume invalidate the sample. A new explicit unlock is required. If observation fails, restart in an unlocked session. The normal desktop and live builds do not use this executable.

The [Windows observer design](../openspec/changes/observe-windows-sample/design.md) describes its separate package and limits. Hosted tests exercise a hidden window with controlled messages and build this exact target. They do not demonstrate a physical lock, suspend, display change or rendered clearing.

## Desktop evidence for the release gate

Run this matrix once the native adapter and an unlocked desktop fixture are available. Use a disposable logged-in profile or VM and synthetic vault and clipboard values. Confirm the guest can enter a supported system sleep state before counting a VM run. Record each case separately for every supported platform.

| Platform | Native events to verify |
| --- | --- |
| macOS | Exercise Lock Screen and identify a verified session-lock signal. Observe system sleep and wake through the `NSWorkspace` sleep and wake notifications. Exercise display-only sleep through the distinct `screensDidSleepNotification`. [Apple NSWorkspace notifications](https://developer.apple.com/documentation/appkit/nsworkspace) |
| Windows | Lock the interactive session and observe `WTS_SESSION_LOCK` for that session through `WM_WTSSESSION_CHANGE`. Exercise sleep and wake through `WM_POWERBROADCAST`. Exercise display-only sleep through a display power notification. [Session change messages](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change) · [Power broadcast messages](https://learn.microsoft.com/en-us/windows/win32/power/wm-powerbroadcast) · [Display power settings](https://learn.microsoft.com/en-us/windows/win32/power/power-setting-guids) |
| Linux GNOME | Lock from the GNOME session and correlate the current session's `LockedHint` with the lock screen. Exercise suspend and resume through logind `PrepareForSleep(true)` and `PrepareForSleep(false)`. Exercise display-only blanking in the same graphical session. [logind D-Bus API](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) |

1. Start unlocked with a populated index and visible fixture item. Hold synthetic sync, item, search, and copy operations just before publication. In a separate run, hold an unlock attempt just before completion. Exercise the relevant native operation. Also run the configured vault timeout while the desktop remains awake and unlocked.
2. For lock, suspend, resume, and a current timeout, capture notification receipt and the owner's lock transition. Verify the old permit and any pending authentication are cancelled, the index is released, and the UI shows a locked view with item data removed. Release held work both while locked and after fresh authentication. Check that delayed results cannot repopulate the index, renderer, or clipboard. Check that OS unlock or wake leaves the vault locked. After a suspend and resume, authenticate and populate a fresh index, then deliver a delayed second resume. Verify it locks again, cancels the fresh work, and clears the fresh index. For shipped SSH or passkey integrations, also hold and release their pending approvals across the same transitions.
3. Repeat locking with an unchanged app-owned copy, then with an intervening write from a second fixture application. Verify conditional clear for the owned copy where the backend can prove ownership and preservation of the replacement. Record unavailable conditional clear explicitly. For display sleep, verify the session and pending work continue if no separate lock, system suspend, or vault timeout occurs. Deliver a held timeout from the previous unlock after a fresh unlock and verify the new session survives.
4. Record the tested commit, platform and OS build, graphical session type where relevant, trigger and native event order, and pass, fail, or blocked status for cancellation, session, index, UI, and clipboard. Include only event names, timing, and fixture assertion outcomes in the evidence.

### Optional Mac power evidence for #28

The [Mac local and Quick Access clients](../openspec/changes/observe-local-mac-power/design.md) require a workspace wake after system sleep and a fresh explicit unlock. If a wake is missing, restart the client. If the workspace receiver disconnects or the app cannot submit a lock notification, it revokes access and requests exit. Close it manually if it remains visible. A successful submission cannot confirm that the renderer cleared its view. Continue to lock explicitly before stepping away.

The isolated developer probe uses the vendored workspace monitor and the core vault service. Run only its synthetic tests during ordinary development. They deliver channel events in memory without subscribing to AppKit.

```sh
cargo test --locked --offline --manifest-path dev/mac-workspace/Cargo.toml
```

For a separately approved physical run in a disposable macOS session, build first and then invoke the binary directly. Keep build logs separate from the evidence.

```sh
cargo build --locked --offline --manifest-path dev/mac-workspace/Cargo.toml
dev/mac-workspace/target/debug/workspace-proof --observe
```

Wait for `ready`. Have the operator exercise one approved case per run. The probe requests no power changes. It listens for up to 180 seconds of monotonic elapsed time, which may exclude time asleep. Record each observed event in order. Compare the observed sequence with the trigger independently. Missing expected events remain blocked even if another event arrived. Exit 0 means at least one delivered event passed all owner checks and none failed. Exit 3 indicates silence, 2 indicates incorrect arguments and 1 indicates failure or the 64-event cutoff.

Each event tests a separate synthetic session with a populated index and held permit. Suspend and resume must cancel the permit, drop the index, remove authority and reject delayed publication and sync. Display sleep must preserve access and allow completion. A fresh fixture after each event exercises repeated revocation. It does not represent user reauthentication. Times measure dequeue after run loop processing in 50 ms slices. They cannot establish revocation before physical sleep. This probe does not run the Tauri adapter, verify the origin of a notification, exercise Lock Screen or timeout, or validate pending authentication, renderer or clipboard behavior.
