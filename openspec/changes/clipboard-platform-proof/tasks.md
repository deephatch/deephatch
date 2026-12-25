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

## Hosted evidence

[PR #54](https://github.com/deephatch/deephatch/pull/54) head `228b96e8012e87cda27b7f310fe0b3eeb6515b30` was checked out directly in the [synthetic clipboard workflow](https://github.com/deephatch/deephatch/actions/runs/51680741854). Both jobs passed.

- [Windows Server 2025 build 10.0.26100](https://github.com/deephatch/deephatch/actions/runs/51680741854/job/159755286405) passed the Win32 ownership, contention, expiry and simulated revocation checks.
- [Ubuntu 24.04.5 with GTK 4.14.5](https://github.com/deephatch/deephatch/actions/runs/51680741854/job/159755286042) passed the ownership checks on bare Xvfb and in GNOME Shell 46.0 with Mutter 46.2 on X11.

[Issue #6](https://github.com/deephatch/deephatch/issues/6) records the separate inconclusive Wayland experiments. No physical desktop or Wayland result is claimed.
