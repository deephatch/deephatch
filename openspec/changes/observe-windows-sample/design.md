## Scope

Use the run command in [desktop evidence](../../../docs/vault-service.md). This private, unpublished target requires Windows 10 or 11. CI uses Server 2025 for compilation and tests. The executable depends on the desktop library, which retains its unsafe-code prohibition. The host rejects missing observers and conflicting host features. No IPC, SDK, live backend, clipboard or global hooks are added. The larger standalone lockfile uses existing desktop source pins. Private Mac notice coverage does not qualify this Windows executable for distribution.

## Registration and status

A dedicated worker owns the hidden top-level window and registers only for its process session. Session zero cannot qualify. The Win32 boundary stays in `dev/windows-session/window.rs`. Only the test target can send controlled messages. Registration precedes status verification. The worker drains before and after each [WTS query](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsquerysessioninformationw). A clean pair of drains and verified active, unlocked status are required. A queued lock during either drain revokes even if the gate already blocks work.

The [level-one flags](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/ns-wtsapi32-wtsinfoex_level1_w) mean zero locked and one unlocked. Windows 7 and Server 2008 R2 reverse these meanings and are unsupported. The query checks size and level before unaligned scalar reads of ID, state and flags. WTS owns the buffer until freed on the worker. No account strings are read or logged. Failure, unexpected state, current-session disconnect or logoff permanently blocks admission. An unlock notification alone cannot restore authority.

## Delivery and limits

The callback lowers readiness before enqueueing revocation. The worker drains at most 64 messages per pump and uses an eight-entry channel. It waits up to 100 ms between observations. A lock latches until unlock and a verified snapshot. Suspend latches until resume. Each lock, suspend and resume invalidates the native generation under the owner mutex before queuing the existing renderer lock event. Receipt, execution and reply check admission. Explicit lock remains available. Reopening admission requires fresh authentication to access any item.

Overflow, dropped routes, worker panic or early return, query failure and failure to queue clearing terminate the sample after closing the gate. Shutdown closes admission, signals the worker and waits up to two seconds for same-thread unregistration, window and class destruction and handle release before joining. A stalled worker is detached on exit and cleanup is then unconfirmed. No watchdog detects a stalled OS call. OS delivery, polling and webview processing are asynchronous. A signal still queued by Windows cannot retract an already submitted result. No physical transitions, visible clearing, display-only sleep, clipboard cleanup or live-vault coverage are established by CI.
