## 1. Session-only creation

- [x] 1.1 Gate native creation, validate input, replace the browse snapshot and invalidate selections.
- [x] 1.2 Provide a labelled form with a lifetime notice and explicit cancel, create and Escape behavior.
- [x] 1.3 Verify native authorization, invalid data, duplicate titles, bounds, masking and revocation.
- [x] 1.4 Test keyboard interaction, cancellation and a late creation result with offline browser IPC.
- [x] 1.5 Extend the native smoke to cover creation, search, reveal and disappearance after fresh unlock.
- [x] 1.6 Confirm the extended smoke in a focused native WebView.

Focused Mac WebView runs passed at [0e567e5](https://github.com/deephatch/deephatch/commit/0e567e52508c5955b507a81e6c04a5c9f02bf330) and [a367632](https://github.com/deephatch/deephatch/commit/a36763212166649634746b2f38b89d81e3da8983). The offline [native smoke](../../../src-tauri/src/native_demo/smoke.js) exercised temporary note creation, search, selection and reveal, then checked the original listing after locking and unlocking again. [Roadmap #17](https://github.com/deephatch/deephatch/issues/17) tracks the separate live write gate.
