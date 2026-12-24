## 1. Development integration

- [x] 1.1 Register the optional Mac shortcut, add an in-window fallback and keep credential entry explicit.
- [x] 1.2 Bind power events and keep display sleep distinct from session revocation.
- [x] 1.3 Add a 10,000-title WebView IPC measurement and a final locked-state check.

## 2. Verification

- [x] 2.1 Run the native policy tests, offline Mac WebView and benchmark.
- [ ] 2.2 Exercise a physical global key press, registration conflict, screen lock and sleep/wake on a dedicated test desktop.
- [ ] 2.3 Establish platform atomic clipboard ownership evidence before enabling copy.
