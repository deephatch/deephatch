## 1. Isolated probes

- [x] 1.1 Drive native Win32 contention and replacement tests from Rust policy.
- [x] 1.2 Check identical-content ownership changes on private AppKit and virtual GTK displays.
- [x] 1.3 Add a restricted hosted workflow and offline refusal tests.

## 2. Evidence

- [x] 2.1 Run the local policy tests, guard tests and private named AppKit probe.
- [x] 2.2 Record Windows and GTK results from the hosted workflow on the reviewed commit.
- [ ] 2.3 Obtain separate GNOME Wayland evidence before extending the Linux finding.

## 3. GNOME Shell on X11

- [x] 3.1 Repeat the hosted GTK probe inside the isolated GNOME harness, checking text and advisory formats before and after replacement.
- [x] 3.2 Test missing isolation, probe failure and loss of the verified shell without opening a clipboard.
- [x] 3.3 Record the hosted GNOME Shell result and version for the reviewed commit.

[Hosted run 51680741854](https://github.com/deephatch/deephatch/actions/runs/51680741854) on commit `228b96e8012e87cda27b7f310fe0b3eeb6515b30` passed Windows job 159755286405 and GTK job 159755286042. The latter included plain Xvfb and GNOME Shell 46.0 with Mutter 46.2 on Xvfb.

## 4. Headless Wayland

- [x] 4.1 Add a required hosted Wayland step with private profile, D-Bus owner, compositor socket and GTK backend checks.
- [x] 4.2 Exercise missing isolation, wrong compositor and lost Shell identity in offline tests.
- [ ] 4.3 Record the hosted two-way GTK selection observation before claiming headless Wayland evidence.
- [x] 4.4 Require a focused input event pair per writer and test ordered requests, lost focus, incomplete events and owner changes offline. Hosted evidence remains pending under 4.3.
