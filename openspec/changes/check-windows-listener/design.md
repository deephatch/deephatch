# Private Windows listener

Run on Windows with `cargo test --manifest-path dev/windows-session/Cargo.toml --locked --features native-proof --test session`. The standalone proof uses the existing versions of windows-sys and windows-link in a separate lockfile. The desktop and live client dependency graphs and unsafe-code prohibitions stay unchanged.

One test thread owns a hidden top-level window, a bounded queue and a synthetic core VaultService. Only window.rs permits unsafe Rust. The guard holds thread-affine handles. It obtains the process session ID and [registers for this session](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification) before unlocking. Failure stops the proof. Cleanup attempts WTS unregistration before window destruction and class removal. Explicit shutdown checks all three operations. Drop also attempts cleanup during unwinding.

The procedure forwards classified events through a thread-local sender. It never borrows the vault or reads pointer payloads. The owner pumps a bounded number of messages and drains the queue between synthetic operations. Close, sender loss, overflow or pump exhaustion ends eligibility. The harness locks the owner and requires fresh registration before attempting another unlock. Messages can only remove authority. A successful OS unlock message grants none.

The test posts scalar session messages and sends power messages synchronously to its own window. It includes [automatic resume](https://learn.microsoft.com/en-us/windows/win32/power/pbt-apmresumeautomatic), even without subsequent user activity. Display settings remain excluded by the shared classifier. No system broadcast is sent.

This checks registration and controlled delivery in the runner session. It cannot demonstrate a physical transition, a continuously running production listener, recovery after a system service restart, the interactive desktop session, or WebView clearing. The [platform matrix](../../../docs/vault-service.md) remains open.
