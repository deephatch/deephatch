## Scope and decisions

Only the private local client starts the guard. Successful native title searches, selections and reveals refresh the current session’s monotonic clock. A stationary note, scrolling and renderer heartbeats do not. Five minutes is the development default. The live smoke binary alone uses four seconds. These are command deadlines, so a compromised renderer issuing valid commands could extend a session.

The native owner checks before commands and samples app and window activation every 500 ms. One foreground check can be pending at a time. If the main loop stalls, the guard continues checking deadlines. Revocation uses the current permit under the owner mutex, drops the collection and advances the generation. Renderer clearing and announcements require event delivery. Scheduling delays, suspension or a blocked UI can delay visible clearing.

Sign-in gets 30 seconds. Loss of authority invalidates the attempt immediately. The blocking worker can finish its network and SDK work but cannot publish a late result. The single slot remains occupied until it finishes.

## Mac limitations

[NSApplication.isActive](https://developer.apple.com/documentation/appkit/nsapplication/isactive) checks foreground activation. The client also tests whether the app is hidden or the vault window lost focus. [NSWorkspace session deactivation](https://developer.apple.com/documentation/appkit/nsworkspace/sessiondidresignactivenotification) describes user switching and cannot establish Lock Screen delivery. No undocumented lock signal or owner setting is used. A quick transition between samples can escape the poll. The existing native focus event and renderer blur remain independent.

The [Mac power adapter](../observe-local-mac-power/design.md) revokes authority on reported system sleep and wake independently of Quick Access. Display sleep remains distinct and does not by itself establish session lock. The monotonic idle timer cannot substitute for sleep notifications. Actual Lock Screen, user switching, physical sleep and wake remain manual release checks under #28.

## Verification

Run `cargo test --locked --manifest-path src-tauri/Cargo.toml --features native-local-host,mac-quick-access` on Mac. Run the local client smoke with `native-live-smoke,mac-quick-access` and a prepared synthetic fixture. It leaves a note visible through timeout, verifies the cleared view and status message, then unlocks again. These checks require no system lock or power changes.
