# Native vault lifecycle delta

## MODIFIED Requirements

### Requirement: Locking transitions

The native owner SHALL enter the locked state for explicit vault lock, OS session lock, system suspend, every system resume, and a due timeout for the current session. It SHALL revoke the active attempt or session, signal cooperative cancellation, release the owned session and index, and run ownership-checked clipboard cleanup. Each system resume SHALL require fresh vault authentication.

#### Scenario: Lock or suspend during authentication

- **WHEN** the owner handles an explicit vault lock, OS session lock, or system suspend during an authentication attempt
- **THEN** the attempt's cancellation signal is set and its eventual completion cannot unlock the vault

#### Scenario: Lock or suspend with an active session

- **WHEN** the owner handles an explicit vault lock, OS session lock, or system suspend with an active session
- **THEN** the session permit is revoked, its cancellation signal is set, and the owned session and index are released

#### Scenario: Resume without a prior suspend

- **WHEN** the owner receives a system resume without having received its suspend notification
- **THEN** it revokes any pending authentication or active session, attempts ownership-checked clipboard cleanup, and requires fresh vault authentication

#### Scenario: Another resume arrives after fresh authentication

- **WHEN** a delayed or duplicate resume arrives after the user has authenticated following a prior resume
- **THEN** the owner locks again, revokes the newly issued permit, releases the newly owned session and index, and attempts ownership-checked clipboard cleanup

## ADDED Requirements

### Requirement: Display-only sleep

The native owner SHALL preserve session state, pending work, and timers when it handles display-only sleep.

#### Scenario: Only the display sleeps

- **WHEN** display-only sleep is reported with a session active and no independent locking event
- **THEN** work remains authorized and existing timers continue independently

### Requirement: Timeout authorization

The trusted scheduler SHALL dispatch a due vault timeout with the permit captured when the timeout was scheduled. The native owner SHALL apply the lock only when the original permit belongs to its current session.

#### Scenario: The current vault timeout expires

- **WHEN** the trusted scheduler dispatches a due timeout carrying the owner's current permit
- **THEN** the owner applies the same revocation and cleanup as an explicit vault lock

#### Scenario: A stale or foreign timeout arrives

- **WHEN** a vault timeout carries a permit from a previous unlock or another service
- **THEN** the owner preserves its current session state and clipboard
