## ADDED Requirements

### Requirement: Receive Mac workspace notifications independently of shortcuts

The synthetic local Mac host SHALL subscribe to system sleep, system wake, logout or power-off requests and display sleep even when global shortcut support is omitted.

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

#### Scenario: Logout or power-off requested

- **WHEN** either Mac observer build receives a workspace power-off notification
- **THEN** it revokes current access and invalidates pending authentication before requesting renderer clearing
- **AND** cancellation of logout does not restore the previous vault session

#### Scenario: Display sleep alone

- **WHEN** only display sleep is reported
- **THEN** that notification preserves the generation and pending authentication

### Requirement: Block access while Mac observation or lock submission is unavailable

The Mac local host and Quick Access sample SHALL deny new non-lock commands before observer setup, while asleep and while native lock submissions are pending. They SHALL reject stale commands and authentication results.

#### Scenario: Repeated notifications while locked

- **WHEN** sleep and wake events arrive repeatedly before their renderer callbacks run
- **THEN** only a workspace wake and submission of every pending lock allow a new explicit unlock
- **AND** the old session remains revoked

#### Scenario: Observer or delivery failure

- **WHEN** the receiver disconnects unexpectedly, unwinds or cannot schedule or emit a renderer lock
- **THEN** the native owner revokes access, denies future unlocks for this process and requests demo exit

#### Scenario: Shutdown with queued work

- **WHEN** the window is destroyed before a queued renderer lock runs
- **THEN** the callback cannot reopen admission or request another exit
