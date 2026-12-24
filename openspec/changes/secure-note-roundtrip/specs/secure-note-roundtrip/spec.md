## ADDED Requirements

### Requirement: Bound synthetic changes

The offline model SHALL permit one bounded personal Secure Note change per owner and reject unsupported content before dispatch.

#### Scenario: A user edits a note with a supported nested extension

- **WHEN** a fresh authenticated snapshot exactly matches the original record and revision
- **THEN** the intent targets the selected ID and carries the original revision
- **AND** only the note body changes and every supported opaque JSON member retains its value and type

#### Scenario: A record cannot be preserved

- **WHEN** the projection contains an unfamiliar top-level field, normalization-sensitive data or an exceeded bound
- **THEN** no intent is dispatched

### Requirement: Require independent confirmation

The offline model SHALL require the correct acknowledgement, a complete resync and independent detail bound to one session and attempt.

#### Scenario: A second item shares the new title

- **WHEN** creation returns a fresh ID and both reads confirm the expected record and unchanged neighbors
- **THEN** the new item is verified by ID despite the duplicate title

#### Scenario: A resync or detail is inconsistent

- **WHEN** either read is incomplete, stale, misbound or differs in supported content
- **THEN** the operation remains unverified and no repeat intent is issued

### Requirement: Fail closed on conflict or interruption

The offline owner SHALL refuse blind retries and discard stale completions.

#### Scenario: Concurrent modification

- **WHEN** preflight detects changed content or a changed revision, or the server reports a stale edit
- **THEN** the operation requires conflict resolution

#### Scenario: An interrupted change may already be saved

- **WHEN** acknowledgement is lost or the session is revoked after dispatch
- **THEN** manual review is required and a late reply cannot authorize another write or publish success
