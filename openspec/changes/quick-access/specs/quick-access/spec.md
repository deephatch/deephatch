## ADDED Requirements

### Requirement: Keyboard entry without new authority

The opt-in Mac client SHALL offer a configurable global shortcut and an in-app trigger. Both SHALL reuse the guarded main window and SHALL NOT authorize a session, reveal a secret or perform clipboard operations.

#### Scenario: Background invocation

- **WHEN** the shortcut is pressed while the window lacks focus
- **THEN** the client revokes old access and raises the locked window

#### Scenario: Conflict

- **WHEN** global registration is unavailable
- **THEN** the user can use the in-app trigger and see the registration status

#### Scenario: Focused unlocked invocation

- **WHEN** the user invokes Quick Access with an open, focused vault
- **THEN** the client hides any revealed detail and focuses a fresh title search

### Requirement: Mac native power notifications

The optional native adapter SHALL forward system sleep and each wake to the vault's locking transition and SHALL distinguish display sleep.

#### Scenario: Repeated wake

- **WHEN** a wake notification arrives after the user authenticates again
- **THEN** the new session and its index are discarded

#### Scenario: Display sleep only

- **WHEN** a display sleep notification arrives without a separate locking event
- **THEN** that notification leaves the current session and pending work unchanged

### Requirement: Measurable search boundary

The offline IPC smoke SHALL measure warm query-to-result p95 using 10,000 synthetic items and SHALL finish locked.

#### Scenario: Warm WebView queries

- **WHEN** the dedicated smoke runs broad, narrow and absent queries
- **THEN** the client validates the result summaries and reports aggregate timing for each case
