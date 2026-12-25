## ADDED Requirements

### Requirement: Isolated callback verification

The developer check SHALL typecheck Apple credential provider callbacks without activating an extension. Its separate test executable SHALL exercise synthetic routing only. No path SHALL return credentials or request operating system configuration.

#### Scenario: Recognized passkey requests

- **WHEN** the test supplies a matching registration or assertion request kind or a list with passkey parameters
- **THEN** the policy distinguishes the three routes and ends each handled request in a single generic failure without additional data

#### Scenario: Unsupported or unauthorized request

- **WHEN** a request kind is mismatched, a list lacks passkey parameters or authorization is absent
- **THEN** the policy issues no ticket and the handler cancels without interaction

### Requirement: Isolated pending work

The test policy SHALL accept at most one pending operation per synthetic owner. Lock or session replacement SHALL immediately invalidate outstanding work.

#### Scenario: Delayed completion

- **WHEN** a prior ticket arrives after lock and a fresh session has already started work
- **THEN** the policy rejects the old ticket without consuming the fresh operation

#### Scenario: Foreign or replayed ticket

- **WHEN** a ticket belongs to another owner or has already been used
- **THEN** the policy rejects it and returns no credential
