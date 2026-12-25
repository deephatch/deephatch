## ADDED Requirements

### Requirement: Reconcile sample import results

The offline client SHALL show a last-import summary only after verifying the existing native reply and the refreshed session records for the current confirmation.

#### Scenario: Current batch succeeds

- **WHEN** a user adds eligible rows from either built-in source and the reply and refreshed types agree
- **THEN** the client offers a summary with counts and exactly one outcome for each of the seven source ordinals
- **AND** the summary distinguishes added now, added earlier this session, not selected and blocked rows
- **AND** previously consumed rows stay distinct from the current selection even after their copies are removed

#### Scenario: Confirmation is uncertain

- **WHEN** the reply is missing, malformed or inconsistent with the refreshed records
- **THEN** the client shows no success summary and does not automatically repeat the batch
- **AND** the next preview uses native source history to identify rows already added

### Requirement: Keep the summary private and temporary

The sample SHALL retain only fixed source and row metadata for the latest confirmed batch in the active session.

#### Scenario: Review outcomes

- **WHEN** the user opens the summary
- **THEN** revealed content is hidden and the summary retains the relevant omission warnings
- **AND** the summary contains no IDs, titles, tokens or item values and requires no extra native command

#### Scenario: Invalidate results

- **WHEN** a subsequent confirmation starts, a copy is edited or removed, or the vault locks
- **THEN** the prior summary is cleared
- **AND** a delayed response from an earlier session cannot restore it
