## Hosted execution

The ordinary sample build and tests still run without launching a GUI. A separate final Ubuntu step creates a new temporary home and runtime directory, Xvfb display and D-Bus session. The harness checks hosted runner settings and the same GNOME Shell process, window manager and bus identity before and after the probe. The existing clipboard modes remain separate. No key injection or focus simulation is used.

Reuse the job’s cached Linux dependencies and pinned Rust 1.100.1 to build the sample-import wrapper with `--locked --offline --features sample-import-smoke`. Select exactly one executable from Cargo JSON using the manifest path, feature and binary target. No guessed paths or uploads. The step is bounded to four minutes, including the existing Shell deadline, a 150-second build bound and 30-second process bound. The existing native 18-second deadline and focus requirements remain in force.

After the build, the runner checks Shell identity again and resolves its unique D-Bus connection. Only that connection, with a matching launched process ID, may receive a request to hide the startup Overview. GNOME Shell 46 exposes [OverviewActive](https://github.com/GNOME/gnome-shell/blob/46.0/data/dbus-interfaces/org.gnome.Shell.xml) as a read/write property. The runner checks that it becomes false and rechecks the same Shell before launching. An unreadable property, changed owner or persistent Overview fails the run. The application itself must still acquire focus and demonstrate focus loss.

## Evidence

The fixed renderer script marks completion only after both masked notes and the fictional Login have been revealed and checked, the Login draft has cleared on lock, and a fresh session shows no copies or consumed archive rows. The native harness checks the packaged window and requires loss of native focus and revocation before emitting archive evidence. The runner accepts only zero exit and the following exact stdout lines in sequence.

```text
DeepHatch native demo smoke: archive verified
DeepHatch native demo smoke: login verified
DeepHatch native demo smoke: PASS
```

The hosted job reports success only after rechecking Shell identity. Failure messages report only the numeric exit status and a fixed native stage label or an unrecognized result. No raw WebView output is forwarded. This exercises fictional data and native IPC in WebKitGTK on virtual X11. It does not qualify physical desktop behavior, Wayland, personal exports or persistent import.
