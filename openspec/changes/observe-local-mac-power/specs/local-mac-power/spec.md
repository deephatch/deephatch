## ADDED Requirements

### Requirement: Receive Mac workspace notifications independently of shortcuts

The synthetic local Mac host SHALL subscribe to system sleep, system wake and display sleep even when global shortcut support is omitted.

#### Scenario: Shortcut support is absent

- **WHEN** the local client is built without Quick Access
- **THEN** it installs the native power observer without registering a global shortcut

### Requirement: Serialize revocation and publication

On receipt of system sleep or any wake the native owner SHALL revoke the current session and invalidate pending authentication before scheduling renderer notification.

#### Scenario: Authentication is in flight

- **WHEN** the owner receives a wake before the pending sign-in publishes
- **THEN** it rejects the late result and keeps the worker slot occupied until the worker finishes

#### Scenario: Repeated wake

- **WHEN** a further wake arrives after fresh authentication
- **THEN** the new session loses access and queued commands from its generation are denied

#### Scenario: Display sleep alone

- **WHEN** only display sleep is reported
- **THEN** that notification preserves the generation and pending authentication
