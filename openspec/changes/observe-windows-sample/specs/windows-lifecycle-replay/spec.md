## ADDED Requirements

### Requirement: Observe only the opt-in Windows fictional sample

The dedicated Windows executable SHALL admit work only after current-session registration, clean drains and an active unlocked observation. It SHALL fail closed on observer loss.

#### Scenario: A notification interrupts startup

- **WHEN** lock arrives during the first observation
- **THEN** queued work is refused and no unlock is admitted until OS unlock and a clean active observation

#### Scenario: A live sample is interrupted

- **WHEN** lock, suspend or resume is delivered
- **THEN** the owner cancels authority and invalidates queued work before requesting renderer clearing
- **AND** the previous session does not return on wake or OS unlock

#### Scenario: Observation becomes unavailable

- **WHEN** registration, query, queue delivery or the worker fails
- **THEN** no later operation can regain access on this observer
