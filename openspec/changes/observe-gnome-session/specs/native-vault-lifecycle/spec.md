## ADDED Requirements

### Requirement: Bind the GNOME sample to the current logind session

The opt-in GNOME sample SHALL require a verified caller session and active signal observation before allowing access. It SHALL revoke native authority on current-session lock, suspend, every resume and loss of observation. Desktop unlock SHALL NOT restore a prior vault session.

#### Scenario: Startup loses its binding

- **WHEN** the owner or caller session changes during subscription or an unlocked state cannot be confirmed
- **THEN** the sample refuses access

#### Scenario: Lock and sleep overlap

- **WHEN** the current session unlocks during system sleep
- **THEN** sample access remains denied during sleep and resume requires fresh vault unlock

#### Scenario: Unrelated activity

- **WHEN** only idle status changes or a different session ends
- **THEN** the observer does not revoke the current session

#### Scenario: Observation is lost

- **WHEN** the bus closes, the owner changes, the session ends or its lock state becomes unobservable
- **THEN** the sample revokes and rejects further access until restart

### Requirement: Guard the explicitly enabled GNOME synthetic loopback session

The opt-in Linux loopback host SHALL enforce the current-session gate at command receipt, local authentication reservation, worker admission and result publication. It SHALL continue accepting lock requests while access is blocked.

#### Scenario: Startup lock arrives before idle

- **WHEN** the current session locks before startup admission completes
- **THEN** a later startup callback cannot admit local authentication while the session remains locked

#### Scenario: Pending authentication crosses revocation

- **WHEN** a lock, suspend, resume or observation failure revokes a pending local attempt
- **THEN** its result cannot publish even after desktop unlock and the worker slot remains occupied until the worker finishes

#### Scenario: Main window destruction or application exit

- **WHEN** the opted-in local host shuts down
- **THEN** it permanently blocks access and revokes the owner before releasing subscriptions
