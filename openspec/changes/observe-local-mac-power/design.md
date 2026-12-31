# Mac local power observer

## Delivery

The native local host and Quick Access share one Mac observer. Tauri setup creates the monitor on the main thread and retains it there. Tauri keeps its application delegate and main loop. Setup fails if the monitor cannot be constructed or the receiver thread cannot start. The existing nsworkspace 0.2.0 wrapper exposes no independent confirmation of subscription delivery.

The wrapper maps [system sleep](https://developer.apple.com/documentation/appkit/nsworkspace/willsleepnotification) to `DidSleep`, [system wake](https://developer.apple.com/documentation/appkit/nsworkspace/didwakenotification) to `DidWake` and [display sleep](https://developer.apple.com/documentation/appkit/nsworkspace/screensdidsleepnotification) to `DidScreenSleep`. The receiver processes each event in order. It does not deduplicate wakes. Display sleep alone leaves the owner unchanged. Focus, activation, timeout, renderer pause detection and Tauri resume remain independent guards.

The vendored `DidPowerOff` event corresponds to [NSWorkspace.willPowerOffNotification](https://developer.apple.com/documentation/appkit/nsworkspace/willpoweroffnotification). It reports a logout request or device power-off. The owner applies its session-lock policy immediately on receipt. A logout request can be cancelled, so delivery cannot prove that the session ended. If the window survives, it requires fresh authentication. Delivery and renderer clearing before exit are unverified.

## Serialization

The receiver applies the native lifecycle transition under the same owner mutex as vault commands. Revocation drops the session and index and advances the generation. A pending authentication slot stays occupied until its worker finishes, but the result cannot publish under the revoked generation. The main thread holds the owner through synchronous reply submission, so a revocation that wins the mutex denies a stale result. A reply already submitted before revocation cannot be recalled.

The receiver releases the owner before scheduling renderer notification. No AppKit call or synchronous wait for a UI-thread callback runs under the receiver's guard. A sleeping process, delayed workspace notification or a busy owner can defer revocation. Visible clearing also depends on the main loop and WebView processing the lock event.

## Admission and recovery

Admission starts closed. The main thread marks the observer ready only after spawning the receiver, subscribing and retaining the monitor. Readiness cannot clear a sleep or terminal block observed during setup. Each locking event blocks new commands before waiting for the owner. Locks remain available. The IPC boundary checks admission before scheduling, and the native owner checks it again for synchronous commands, local sign-in reservation and publication.

System sleep requires a subsequent workspace wake. Repeated sleep notifications set the same sleep flag. Each revocation independently requires successful submission of its renderer lock event. A wake clears only the sleep flag. After the last successful submission, fresh authentication is possible. Display sleep does not require a wake. A cancelled logout can allow a new authentication after submission. Nothing restores an old session.

Unexpected receiver disconnect, an unwinding receiver panic or a reported scheduling or emission error closes admission permanently, revokes native authority and requests demo exit. Window destruction and app exit close the gate without requesting another exit. A callback left in the queue cannot reopen it. Restart the demo if observation fails or a wake never arrives.

Successful emission confirms submission only. The adapter cannot prove that the WebView handled the event, recover a silent subscription failure or detect a stalled main loop. Renderer tests inject the existing lock event separately and check pending password bytes and visible detail. No new event, permission or physical power action is required.

## Evidence boundaries

Unit tests feed typed workspace events to the native owner without posting OS notifications. Run `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml --lib --features native-local-host` on macOS and repeat with `native-local-host,mac-quick-access` and `mac-quick-access`. No credential or service is needed.

Actual Lock Screen and user switching are separate signals. No session lock API is added. Physical sleep and wake, locked-screen behavior, renderer clearing, and the Windows and GNOME equivalents remain open under [#28](https://github.com/deephatch/deephatch/issues/28).
