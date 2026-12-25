## ADDED Requirements

### Requirement: Bind a bounded draft to one selection

The offline editor SHALL accept only a current selected personal Secure Note with a live session, a nonzero context generation and an exact opaque revision. It SHALL permit one dispatch per explicit valid body change without logging note text.

#### Scenario: Invalid input

- **WHEN** a snapshot mismatches the selection or an edit is empty, unchanged or exceeds 4096 UTF-8 bytes
- **THEN** no request for that input can be dispatched

#### Scenario: Explicit conflict

- **WHEN** a current attempt receives definitive conflict
- **THEN** the draft remains available while the same unlocked selection is current
- **AND** continuing the draft requires user reconciliation against a fresh different revision and another explicit change

### Requirement: Confirm a save or retain uncertainty

The editor SHALL require a fresh personal note readback bound to the acknowledged attempt before reporting success. It SHALL never retry automatically or choose another route.

#### Scenario: Confirmed change

- **WHEN** a distinct acknowledgement revision is followed by a fresh observation matching the note identity, revision and proposed body exactly
- **THEN** the editor confirms the save and drops the draft

#### Scenario: Revocation or ambiguity

- **WHEN** selection, session or context changes, or the outcome becomes uncertain
- **THEN** the editor discards the draft and rejects late completion
- **AND** an unresolved dispatch blocks subsequent work across locks until explicit trusted resolution of that case
