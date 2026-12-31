## ADDED Requirements

### Requirement: Windows registration and callback proof

The opt-in test SHALL register a hidden top-level window for its process session and route synthetic lock, suspend and resume messages through the shared classifier to a synthetic owner.

#### Scenario: Current and foreign sessions

- **WHEN** a foreign lock, current session lock or unlock is queued to the private window
- **THEN** only the current session lock revokes access and unlock never restores it

#### Scenario: Power delivery

- **WHEN** suspend, automatic resume or interactive resume is sent to the window
- **THEN** active access is revoked, including after fresh authentication, and automatic resume also cancels pending authentication

#### Scenario: Listener unavailable

- **WHEN** registration fails, the window receives close or the event queue overflows
- **THEN** the proof stops before unlock or locks the current owner and rejects continued delivery on that registration

#### Scenario: Checked teardown

- **WHEN** the test closes a registered listener
- **THEN** unregistration, window destruction and class removal must succeed and a new listener can register on the same thread

### Requirement: Refuse work after observer loss

The Windows proof SHALL drain the observer before admitting each synthetic operation and permanently close admission on a missing or failed registration.

#### Scenario: Close or overflow precedes queued work

- **WHEN** delivery fails while an unlock completion or sync is queued
- **THEN** the owner revokes pending or active authority and skips that operation
- **AND** an OS unlock or later apparently healthy result cannot admit a new authentication on that guard

#### Scenario: A healthy drain delivers a locking event

- **WHEN** an operation encounters a lock, suspend or resume during its admission check
- **THEN** the observer revokes the previous generation and skips the operation
- **AND** a later clean drain permits a separate explicit unlock
