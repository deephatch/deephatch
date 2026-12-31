## ADDED Requirements

### Requirement: Explicit lossless staging for one fictional personal note

The native rehearsal SHALL accept only an explicitly selected personal Secure Note in a checked bounded fictional archive and return its complete title and body only on approval.

#### Scenario: Matching titles

- **WHEN** multiple rows share a title and one eligible account, vault and item identity is approved against unchanged bytes
- **THEN** only that exact note is staged in memory with both strings preserved

#### Scenario: Selection cannot be verified

- **WHEN** identity is missing or ambiguous, the stream fails validation, the row is omitted or any selected field cannot be preserved
- **THEN** the operation refuses staging with fixed diagnostics

#### Scenario: Changed source or cancelled decision

- **WHEN** the caller cancels or supplies different bytes on approval
- **THEN** the decision is consumed without returning any note

#### Scenario: Inventory remains aggregate

- **WHEN** the inventory command receives a stageable archive
- **THEN** it reports counts, zero migrated items and no source identifiers or field values
