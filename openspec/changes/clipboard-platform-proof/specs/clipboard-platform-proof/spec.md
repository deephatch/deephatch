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
