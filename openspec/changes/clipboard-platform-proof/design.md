## Context

Clipboard managers can retain a copy independently. Markers express intent only. Reading back text would expose other applications' data and would fail to distinguish identical replacements.

## Goals / Non-Goals

Exercise ownership, stale timers, exclusion and simulated lock or suspend cleanup. Do not install an application backend, subscribe to actual power events, inspect user clipboard contents or authorize distribution.

## Decisions

### Isolation

Use explicit GitHub-hosted jobs in this repository, a step-specific opt-in and platform checks. These prevent accidental local execution. Environment variables can be forged and provide no security boundary against a malicious caller. Run Windows and GTK probes only through the dedicated workflow. The GTK job also requires a new Xvfb display. No payload reads, real secrets, caches or uploaded artifacts.

### Windows

Use a message-only window and eagerly allocated Unicode text plus the three [history and cloud hints](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history). Refuse the initial write if an owner exists, format count is nonzero or enumeration fails. Subsequent writes require our previous state. Require a nonzero [sequence number](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber) stable across close. Publish Unicode, ANSI and OEM text plus an explicit US English locale to avoid [synthesized text conversions](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#synthesized-clipboard-formats) and [automatic locale insertion at close](https://learn.microsoft.com/en-us/windows/win32/dataxchg/standard-clipboard-formats). Reject any owner or sequence transition across close. Delayed rendering and arbitrary sequence wrap are outside this short experiment.

The Rust driver passes synthetic instants to the actual policy. Its worker holds [OpenClipboard](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-openclipboard) continuously across matching the sequence and owner, a second process attempting to open, rechecking identity and emptying. Another test holds an external open before cleanup. A final process republishes the exact fixture and markers. Verify the changed sequence and available formats survive cleanup. Leave that fixture to hosted VM disposal.

### macOS and Linux

Compile `swiftc dev/clipboard/named.swift -o /tmp/dh-named-proof` and run the resulting executable for the named-board observation. A random UUID scopes both processes. AppKit [changeCount](https://developer.apple.com/documentation/appkit/nspasteboard/changecount) detects replacement. The only clear starts a synthetic write, and the creator releases the private board at exit.

GTK4 observes [is_local](https://docs.gtk.org/gdk4/method.Clipboard.is_local.html) and an advisory MIME type across writers. Run the same two-process fixture on a fresh Xvfb display under GNOME Shell after the plain X11 test. The shared desktop harness uses a temporary home, private runtime directory and session bus, and in-memory settings. Require the expected D-Bus PID, Shell version and X11 window manager before and after the bounded probe. Both writers must own their local selection and advertise text and the password-manager hint. The first process must then see remote ownership with both formats while the replacement process remains alive.

No separate check and clear is safe on this evidence. Virtual X11 does not prove a GNOME Wayland session or clipboard-manager behavior.

## Risks / Trade-offs

A pre-populated Windows runner, a missing GUI session or unexpected sequence transitions can fail the job. Preserve the failure for investigation and keep application copy disabled. A successful job is scoped to that runner and those eager formats. A production adapter still needs platform review, lifecycle integration and a safe token lifetime.

## Headless GNOME Wayland

The workflow starts a second GNOME Shell on a virtual monitor in a new private home, runtime directory and D-Bus session. Disable X11 and refuse inherited display connections. Before and after the GTK experiment, compare the Unix socket peer PID and D-Bus owner with the launched Shell process and check the Shell version. Both GTK processes also check the socket peer, actual GDK Wayland display type and expected display name before publishing.

[Wayland selection notifications](https://wayland.freedesktop.org/docs/book/Protocol.html) depend on keyboard focus. The second window must observe both offered formats before replacing the fixture. Both windows remain mapped. The initial writer must lose activation and local ownership before requesting one focus cycle. It must regain activation and see remote ownership and both formats while the second writer retains ownership. A missing offer, denied focus, failed compositor startup or wrong backend fails the job. No clipboard bytes are retrieved. A successful run covers one headless compositor configuration only. Physical sessions, history retention and exclusive conditional clearing remain unproven.

### Headless keyboard and startup

[Run 51681544325](https://github.com/deephatch/deephatch/actions/runs/51681544325/job/159757941892) reached the private compositor but timed out waiting for initial GTK activation before publishing. A virtual monitor alone does not establish a keyboard seat. The harness now waits for Shell startup and sends one Escape press and release using [Mutter’s session interface](https://github.com/GNOME/mutter/blob/46.2/data/dbus-interfaces/org.gnome.Mutter.RemoteDesktop.xml) to create a virtual keyboard and dismiss the initial overview. Only the launched compositor’s verified unique session-bus owner may receive the request. No screen recording or clipboard sharing is enabled. Stop the session on completion or failure. Require GTK keyboard availability and real window activation for each writer before proceeding.

### Ordered focus return

[Run 51682063573](https://github.com/deephatch/deephatch/actions/runs/51682063573/job/159759660821) verified keyboard availability and the first remote offer but timed out waiting for the return offer after hiding the second surface. That timeout did not distinguish missing reactivation from missing formats. [GTK source cancellation](https://github.com/GNOME/gtk/blob/4.14.2/gdk/wayland/gdkclipboard-wayland.c#L114-L126) can reset the local offer. Drain this transition before requesting a fresh offer.

The first client signals readiness over a private pipe. The harness rechecks the Shell PID, version, socket peer and unique bus owner, then sends the fixed [GNOME cycle-windows shortcut](https://github.com/GNOME/gsettings-desktop-schemas/blob/46.0/schemas/org.gnome.desktop.wm.keybindings.gschema.xml.in#L112-L115) through the same virtual keyboard. No arbitrary keys are accepted. Require real activation, remote ownership, both MIME types and confirmation that the other process still owns the replacement. The experiment never reads payloads.

### A fresh input event for each Wayland writer

[Run 51682587854](https://github.com/deephatch/deephatch/actions/runs/51682587854/job/159761410544) reached both GTK keyboards and the first remote offer. The initial writer timed out waiting for cancellation. Without cancellation it never requested the return shortcut, so the second window also timed out waiting to lose focus. Neither timeout establishes that a valid replacement was accepted.

The runner used GTK 4.14.5 and Mutter 46.2. [GTK sets the selection with the last implicit grab serial](https://github.com/GNOME/gtk/blob/4.14.5/gdk/wayland/gdkdevice-wayland.c#L558-L567), which can come from [a focused keyboard event](https://github.com/GNOME/gtk/blob/4.14.5/gdk/wayland/gdkseat-wayland.c#L1322-L1336). [Mutter ignores equal or older serials when it already has a source](https://github.com/GNOME/mutter/blob/46.2/src/wayland/meta-wayland-data-device.c#L917-L925). The startup Escape preceded both clients. Neither client had to receive input before publishing. Reusing an initial serial is a plausible explanation. The failed run did not capture serials.

Within the original 25-second request budget, require three ordered private pipe markers. Each writer requests one fixed Escape press and release after activation. The second must also have the first remote offer. Capture both events on that writer and require continued focus before publishing. Recheck the compositor and virtual keyboard owner before each gesture. The final marker still requires loss of initial focus and cancellation before the one return shortcut. Keep both ownership and format checks. Never record input values, add a retry, read clipboard data or fall back to another display.
