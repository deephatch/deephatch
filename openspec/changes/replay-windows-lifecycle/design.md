# Windows lifecycle replay

Supply a synthetic current session ID and the scalar arguments from the [session change](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change) and [power broadcast](https://learn.microsoft.com/en-us/windows/win32/power/wm-powerbroadcast) message families. In the fixture, code 7 means session lock in the first family and resume in the second. Code 8 means session unlock or a legacy resume. Compare full-width arguments without truncation. Ignore power-setting notifications, including display changes, without interpreting their pointer payload.

Exercise the same synchronized owner as the Mac observer. The classifier is compiled only in the local host test binary. Its current session ID is provided by the test, never by a renderer. There is no listener in the Windows application yet.

Future Windows integration must establish the process session independently, [register for the current session](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification), pair registration with teardown, and handle registration and observer failures. Native delivery, timing, WebView clearing, and physical lock and power testing remain open under the [platform matrix](../../../docs/vault-service.md).
