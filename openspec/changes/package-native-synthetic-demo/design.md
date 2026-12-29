# Design

## Packaged window

The feature selects packaged local HTML, JavaScript, and CSS for a separate native demo window configuration. The renderer starts locked and has one sample-unlock action. The native owner loads the checked-in fixture and owns browse authorization. Search receives summaries, and selecting a Secure Note prepares a separate explicit reveal. Card and identity details show the item kind and identity. The UI uses stable IDs to distinguish equal titles. The local macOS bundle helper wraps an ordinary demo build for private development.

The native window revokes access on focus loss and sends a lock notification. The renderer clears queries, summaries, selections, and revealed text immediately on lock, focus loss, or hidden visibility. It treats a timing discontinuity as a lock and checks session and request identity before applying asynchronous results. Search and selection mutations run in order, and superseded queued requests are skipped. A late successful unlock revokes only the token in that reply. Focus returns to unlock when the window is active.

## Verification

Exercise the renderer with fake IPC that controls delivery order, and the native feature with synthetic fixtures. Verify the packaged WebView on macOS, including focus loss and keyboard navigation. The demo requires no account or credential input. The native event-loop resume notification and renderer timing check are separate from physical macOS sleep and wake verification.

The local Vaultwarden preview shares the demo renderer. Test it offline using a synthetic IPC bridge and Chromium’s accessibility tree. Associate instructions with focused controls and keep note content outside live regions. The test covers exposed semantics and keyboard focus. It cannot establish spoken output in the packaged WebView.

## Private packaging checks

The Mac wrapper reports fixed guidance for argument, validation, file and signature failures. Capture both output streams from each codesign call and preserve strict verification, ad hoc signing when needed and cleanup after failure. The separate developer check scans one trusted local regular file in overlapping chunks for the current home directory’s filesystem bytes. It does not launch or modify the executable. A negative result covers one literal byte sequence in one input and grants no release approval.
