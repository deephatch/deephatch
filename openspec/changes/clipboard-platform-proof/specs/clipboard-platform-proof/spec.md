## ADDED Requirements

### Requirement: Isolate synthetic clipboard experiments

The probes SHALL publish fixed synthetic bytes only and SHALL avoid retrieving clipboard payloads. Windows and GTK runs SHALL require the dedicated GitHub-hosted workflow environment. AppKit SHALL use a disposable UUID-named board.

#### Scenario: Accidental local invocation

- **WHEN** a Windows or GTK invocation lacks an expected hosted condition
- **THEN** it exits before platform clipboard initialization

#### Scenario: Occupied Windows runner

- **WHEN** the initial Windows board has an owner, contains formats or fails format enumeration
- **THEN** the probe refuses to empty or replace it

### Requirement: Exercise native exclusion during expiry

The Windows experiment SHALL hold one exclusive clipboard open from owner and sequence validation through deletion. It SHALL exercise the existing Rust cleanup policy with synthetic time.

#### Scenario: Newer write and late timer

- **WHEN** two writes succeed and the old timer fires
- **THEN** the old timer is stale and only the current timer can expire the current write at the default twenty seconds

#### Scenario: Competing process

- **WHEN** a second process tries to open the clipboard after comparison but before deletion
- **THEN** it must fail to acquire the open and the original worker must verify its identity again before emptying

#### Scenario: Immediate revocation

- **WHEN** simulated lock or suspend requests cleanup
- **THEN** matching ownership permits cleanup and a busy clipboard retires the request without a later retry

#### Scenario: Identical external write

- **WHEN** a different Windows process publishes the same bytes and advisory markers
- **THEN** cleanup preserves the replacement sequence and formats

### Requirement: Limit observational evidence

AppKit and GTK probes SHALL detect identical external replacement and verify advisory marker presence without using those markers as ownership credentials or enabling application copy.

#### Scenario: Separate process republishes synthetic fixture

- **WHEN** the second process writes the same fixture on the isolated board
- **THEN** AppKit observes a changed counter or GTK observes loss of local ownership, as appropriate
- **AND** neither performs expiry cleanup based on that observation

### Requirement: Verify the GNOME Shell environment

The hosted Linux job SHALL retain the plain GTK check and repeat it with a fresh isolated GNOME Shell on X11. Both checks SHALL require the text and advisory formats while observing loss of local ownership.

#### Scenario: GNOME Shell observation

- **WHEN** the hosted proof runs under GNOME Shell on a disposable display with a private home, runtime directory and D-Bus session
- **THEN** the harness requires a successful GTK probe between checks of the same Shell process, version and X11 window manager
- **AND** the result establishes neither Wayland behavior nor ownership-conditioned clearing

#### Scenario: Missing isolation or failed probe

- **WHEN** hosted isolation conditions are missing, the probe fails or the expected shell disappears
- **THEN** the harness fails without claiming GNOME clipboard evidence

### Requirement: Verify a separate native Wayland observation

The hosted Linux proof SHALL run a dedicated headless GNOME Wayland session without X11 fallback. The private socket peer and session bus owner SHALL match the launched compositor before and after the proof. Both writers SHALL verify their actual GTK backend and private display before writing.

#### Scenario: Two focused writers

- **WHEN** the second activated window observes remote text and advisory formats and publishes the same fixture
- **THEN** the first window must regain activation and observe both formats with remote ownership while the second process remains alive

#### Scenario: Missing or ambiguous evidence

- **WHEN** isolation, focus, ownership, display identity or format verification fails
- **THEN** the workflow fails without substituting the X11 result or enabling application copy

#### Scenario: Fresh Wayland writer input

- **WHEN** either focused writer is ready to publish in the private headless session
- **THEN** the harness revalidates the compositor and keyboard service owner and sends a fixed Escape press and release
- **AND** the writer must observe both events in order while active before publishing
- **AND** a missing or out-of-order request, changed owner or incomplete gesture fails the proof

#### Scenario: Return focus remains conditional on cancellation

- **WHEN** the first writer has lost activation but still reports local ownership
- **THEN** the harness must withhold the return shortcut and fail if cancellation never arrives
