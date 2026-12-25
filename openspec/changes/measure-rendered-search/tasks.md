## 1. Verify warm search

- [x] 1.1 Reproduce the missing second timing series in the Chromium test and missing report validation in Rust.
- [x] 1.2 Keep the direct IPC measurement and add an isolated, bounded initial browse for the rendered session.
- [x] 1.3 Exercise the packaged renderer assets with fake IPC in Chromium, including input, keyboard focus and final lock. Run the native search feature tests and formatting checks.
- [x] 1.4 Verify both measurements and the final lock in the native Mac WebView and record the reference configuration.
- [x] 1.5 Test deadline enforcement, stalled requests, command rejection, count mismatch, focus interruption and lock without retry. Document the failed follow-up, startup failure and separate foreground verification.
