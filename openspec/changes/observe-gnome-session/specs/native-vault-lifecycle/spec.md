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
