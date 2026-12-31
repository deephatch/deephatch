## ADDED Requirements

### Requirement: Approved fictional archive copy in the sample session

The opt-in sample SHALL publish only a single explicitly approved eligible note from its built-in checked ZIP. It SHALL reject untrusted source input, blocked rows and stale approvals.

#### Scenario: Identical titles

- **WHEN** the user chooses one of the two eligible rows and confirms
- **THEN** the selected copy opens masked and reveal shows the body for that exact row
- **AND** the inactive third row remains unavailable

#### Scenario: A second copy matches the first title

- **WHEN** the remaining row is selected
- **THEN** explicit Keep both consent is required and the first copy remains unchanged

#### Scenario: Cancel or lock

- **WHEN** a matching cancellation is received or the session locks
- **THEN** the old preview cannot authorize any copy
- **AND** lock clears previously published copies and pending decisions
