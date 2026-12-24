# Native vault lifecycle

## Purpose

Define how the native vault owner authorizes access, revokes in-flight work, and releases session state when it locks.

## Requirements

### Requirement: Authentication attempt ownership

The native vault service SHALL start locked and accept at most one current authentication attempt. Only a successful completion for the service's own current attempt SHALL create an unlocked session, with a fresh permit and an empty search index.

#### Scenario: Authentication fails

- **WHEN** the current attempt returns an authentication failure
- **THEN** the owner retires that attempt, issues no permit, and accepts a new attempt

#### Scenario: Another service returns an authentication result

- **WHEN** an authentication result carries an attempt from another service
- **THEN** the owner rejects the result and leaves its own attempt intact

#### Scenario: Authentication succeeds

- **WHEN** the trusted native authenticator finishes the current attempt successfully
- **THEN** the owner retires the attempt and opens a new session with an empty index

### Requirement: Original work permit at publication

The serialized native owner SHALL check the original work permit against its current session at each native access or publication boundary, including sync installation, result delivery, and clipboard writes. Deferred work SHALL carry the permit issued when the operation began.

#### Scenario: Stale work arrives after reauthentication

- **WHEN** work that started before a lock returns after a subsequent successful unlock
- **THEN** the owner rejects the old permit without installing its index, publishing its result, or invoking its clipboard writer

#### Scenario: Another service presents its current permit

- **WHEN** a permit issued by another service is presented to an unlocked owner
- **THEN** access and publication are denied

### Requirement: Locking transitions

The native owner SHALL enter the locked state when it handles an explicit vault lock or system suspend. It SHALL revoke the active attempt or session, signal cooperative cancellation, release the owned session and index, and run ownership-checked clipboard cleanup.

#### Scenario: Lock or suspend during authentication

- **WHEN** the owner handles an explicit vault lock or system suspend during an authentication attempt
- **THEN** the attempt's cancellation signal is set and its eventual completion cannot unlock the vault

#### Scenario: Lock or suspend with an active session

- **WHEN** the owner handles an explicit vault lock or system suspend with an active session
- **THEN** the session permit is revoked, its cancellation signal is set, and the owned session and index are released

### Requirement: Ownership-checked clipboard cleanup

On lock, the native owner SHALL discard the prior clipboard expiry and request a conditional clear only for a tracked write with verified ownership. The backend SHALL compare the ownership token and clear within the same operation or exclusion scope.

#### Scenario: Another application replaces the clipboard

- **WHEN** the owner handles a lock after another application replaces its clipboard write
- **THEN** conditional cleanup preserves the replacement

#### Scenario: A clipboard expiry from the previous session fires

- **WHEN** a prior clipboard expiry is delivered after a lock and a later clipboard write
- **THEN** that expiry cannot clear the later write
