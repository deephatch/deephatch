## 1. Isolated probes

- [x] 1.1 Drive native Win32 contention and replacement tests from Rust policy.
- [x] 1.2 Check identical-content ownership changes on private AppKit and virtual GTK displays.
- [x] 1.3 Add a restricted hosted workflow and offline refusal tests.

## 2. Evidence

- [x] 2.1 Run the local policy tests, guard tests and private named AppKit probe.
- [ ] 2.2 Record Windows and GTK results from the hosted workflow on the reviewed commit.
- [ ] 2.3 Obtain separate GNOME Wayland evidence before extending the Linux finding.

## 3. GNOME Shell on X11

- [x] 3.1 Repeat the hosted GTK probe inside the isolated GNOME harness, checking text and advisory formats before and after replacement.
- [x] 3.2 Test missing isolation, probe failure and loss of the verified shell without opening a clipboard.
- [ ] 3.3 Record the hosted GNOME Shell result and version for the reviewed commit.
