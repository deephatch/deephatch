## 1. Isolated probes

- [x] 1.1 Drive native Win32 contention and replacement tests from Rust policy.
- [x] 1.2 Check identical-content ownership changes on private AppKit and virtual GTK displays.
- [x] 1.3 Add a restricted hosted workflow and offline refusal tests.

## 2. Evidence

- [x] 2.1 Run the local policy tests, guard tests and private named AppKit probe.
- [x] 2.2 Record Windows and GTK results from the hosted workflow on the reviewed commit.
- [x] 2.3 Obtain separate GNOME Wayland evidence before extending the Linux finding.

## 3. GNOME Shell on X11

- [x] 3.1 Repeat the hosted GTK probe inside the isolated GNOME harness, checking text and advisory formats before and after replacement.
- [x] 3.2 Test missing isolation, probe failure and loss of the verified shell without opening a clipboard.
- [x] 3.3 Record the hosted GNOME Shell result and version for the reviewed commit.

## Hosted evidence

[PR #54](https://github.com/deephatch/deephatch/pull/54) head `228b96e8012e87cda27b7f310fe0b3eeb6515b30` was checked out directly in the [synthetic clipboard workflow](https://github.com/deephatch/deephatch/actions/runs/51680741854). Both jobs passed.

- [Windows Server 2025 build 10.0.26100](https://github.com/deephatch/deephatch/actions/runs/51680741854/job/159755286405) passed the Win32 ownership, contention, expiry and simulated revocation checks.
- [Ubuntu 24.04.5 with GTK 4.14.5](https://github.com/deephatch/deephatch/actions/runs/51680741854/job/159755286042) passed the ownership checks on bare Xvfb and in GNOME Shell 46.0 with Mutter 46.2 on X11.

## 4. Headless Wayland

- [x] 4.1 Add a required hosted Wayland step with private profile, D-Bus owner, compositor socket and GTK backend checks.
- [x] 4.2 Exercise missing isolation, wrong compositor and lost Shell identity in offline tests.
- [x] 4.3 Record the hosted two-way GTK selection observation before claiming headless Wayland evidence.
- [x] 4.4 Require a focused input event pair per writer and test ordered requests, lost focus, incomplete events and owner changes offline.

The first three attempts under [#6](https://github.com/deephatch/deephatch/issues/6) were inconclusive. They timed out at [initial activation](https://github.com/deephatch/deephatch/actions/runs/51681544325), [return offer](https://github.com/deephatch/deephatch/actions/runs/51682063573) and [initial source cancellation](https://github.com/deephatch/deephatch/actions/runs/51682587854).

[Run 51739656577](https://github.com/deephatch/deephatch/actions/runs/51739656577) on `97fb338470dfa61ca8da192c623303246b761d5b` passed [Windows](https://github.com/deephatch/deephatch/actions/runs/51739656577/job/159947356953) and [GTK](https://github.com/deephatch/deephatch/actions/runs/51739656577/job/159947357324) on bare X11, GNOME X11 and headless GNOME Wayland. The Wayland result covers focused synthetic replacement, return of focus and remote format observation. It establishes neither physical desktop behavior nor conditional clearing on Wayland.
