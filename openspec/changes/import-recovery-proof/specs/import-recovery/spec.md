## ADDED Requirements

### Requirement: Account for synthetic import losses

The planner SHALL count each source item in the report or omitted total. It SHALL reject damaged attachment streams without exposing source names or values.

#### Scenario: Active record has no recognized fields

- **WHEN** an active supported record supplies no candidate fields
- **THEN** it contributes a fixed review reason even beyond the displayed row limit

#### Scenario: A ZIP attachment fails validation

- **WHEN** a linked or unreferenced file fails the length or CRC check
- **THEN** the entire plan fails without producing partial results or extracting plaintext to disk

### Requirement: Resolve ambiguous uploads safely

The offline simulator SHALL require a recorded parent before attachment work and bind reconciliation to the current plan, destination, item attempt, parent and upload attempt.

#### Scenario: The response was lost

- **WHEN** a single authoritative observation confirms storage for the exact current intent
- **THEN** the model reports completion without another upload

#### Scenario: A retry could create a duplicate

- **WHEN** storage remains ambiguous or evidence conflicts
- **THEN** the model leaves the attachment unresolved and issues no new intent

#### Scenario: The server rules out acceptance

- **WHEN** one matching terminal failure excludes later acceptance and a fresh sequence is available
- **THEN** the model records a new intent before retry and ignores stale evidence for the prior attempt
