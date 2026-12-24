## ADDED Requirements

### Requirement: Recover across child exits

The synthetic integration test SHALL run recovery in fresh processes and retain only fixed synthetic markers in its own temporary directory.

#### Scenario: Both acknowledgements are lost

- **WHEN** one child exits after simulated create acceptance and its successor exits after simulated attachment storage
- **THEN** another process confirms the exact parent and upload through the existing recovery model
- **AND** repeated confirmation leaves exactly one create and one upload in the simulated request record

### Requirement: Hold on ambiguous retained state

The supervisor SHALL verify that an unresolved restart neither completes the item nor sends another request.

#### Scenario: Evidence does not establish the next transition

- **WHEN** the journal is missing, stale or mismatched, or the simulated server evidence is missing or contradictory
- **THEN** recovery reports a hold without changing the retained markers
