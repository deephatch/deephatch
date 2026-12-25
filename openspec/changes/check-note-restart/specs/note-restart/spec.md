## ADDED Requirements

### Requirement: Never repeat a write during recovery

The synthetic driver SHALL exit the writing process after simulated acceptance and restart in a new process. The recovery owner SHALL issue zero writes.

#### Scenario: Acknowledgement missing

- **WHEN** the writer exits before acknowledging a create or edit, or the journal is missing, damaged or belongs to another attempt
- **THEN** the outcome remains unresolved even when simulated acceptance is present

### Requirement: Verify both reads after restart

The recovered owner SHALL require a validated receipt and fresh authorized full and detail reads bound to one new attempt.

#### Scenario: Matching evidence

- **WHEN** both reads exactly confirm the acknowledged record and the full read includes every unchanged neighbor
- **THEN** the owner verifies the synthetic operation without returning a write intent

#### Scenario: Conflicting or unavailable evidence

- **WHEN** a read is stale, incomplete or inconsistent, a neighbor changes, an extra record appears or the session is revoked
- **THEN** the owner cannot publish success or submit a replacement write
