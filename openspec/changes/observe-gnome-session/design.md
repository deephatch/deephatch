## Scope and operation

For [#28](https://github.com/deephatch/deephatch/issues/28), build the synthetic sample on Linux with `cargo run --locked --manifest-path src-tauri/Cargo.toml --features gnome-session` after preparing the sample UI. The observer uses the existing GTK main loop and a dedicated connection to the conventional system bus socket. It neither starts logind nor inhibits sleep. The sample never accepts a supplied session identifier.

## Admission and recovery

Resolve the [logind](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html) bus owner and caller session via GetSessionByPID with zero. Require acknowledged subscriptions before reading LockedHint and PreparingForSleep. Confirm both identities again and wait for main-loop idle before admitting commands. A lock or suspend observed during startup remains effective. Failure to match the caller to a session, including some applications launched from user services, prevents startup. Never guess from an environment variable or choose another session.

Session lock, suspend and each resume clear native access before notifying the renderer. Ordinary unlock of the desktop only releases one reason to block commands. The user must unlock the sample separately. If logind disappears, the current session ends, a relevant notification is invalid or the connection closes, keep access blocked. Quit the sample, restore the system service and restart in an unlocked GNOME login session. Never reconnect automatically. Display blanking alone has no logind lock meaning. Focus loss still revokes independently.

## Evidence limits

The observer requests no delay inhibitor. The OS can suspend before signal delivery or before native revocation and renderer clearing finish. Every delivered resume therefore revokes again. The unit tests use synthetic variants without a system bus. Actual delivery, compositor lock timing, suspend scheduling, WebView clearing and clipboard ownership still require an attended GNOME session. No secret-bearing client is qualified by these tests.
