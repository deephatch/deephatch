# Mac Quick Access

## Context

The development client already owns a guarded, read-only main window and drops the vault on focus loss. Quick Access reuses that window and adds no commands or renderer capabilities.

## Decisions

Use the explicit `mac-quick-access` feature and register one allowlisted global shortcut with the Mac event loop. The fixed options use the operating system's accelerator registration. Media keys, general key monitoring and arbitrary key strings are excluded. A conflicting or disabled shortcut leaves the in-window button and Command K available. Registration ends with the process. A background activation revokes the prior session before it raises the window. The unlock control still requires an explicit action. A focused activation clears the current reveal and moves to search.

Subscribe only to system sleep, system wake and display sleep on [NSWorkspace](https://developer.apple.com/documentation/appkit/nsworkspace). Retain the observer on the main thread and use the existing Tauri run loop. Dispatch received events back to the serialized native owner. System sleep and every wake invalidate queued work, remove the native session and notify the renderer. Display sleep alone has no such effect. Scheduling delays can defer receipt until wake. The existing focus-loss, timing-gap and resume guards remain independent. Session switching is distinct from a verified Lock Screen signal. Physical lock, sleep and wake tests remain release gates.

[NSPasteboard.changeCount](https://developer.apple.com/documentation/appkit/nspasteboard/changecount) can identify a change between observations. A separate clear can race a later write. Copy and expiry remain disabled because this integration has no atomic conditional clear. The synthetic clipboard policy tests never change the system pasteboard.

Use a separate offline WebView process to send serial title queries and time the interval from invocation through JavaScript deserialization. Record nearest-rank p95 over 200 samples per query after 20 warmups. Assert expected counts and first IDs outside the timed interval. Cold startup, indexing and DOM rendering are separate costs. The script reports three bounded integers and confirms the native session has ended. Never log arbitrary WebView titles.
