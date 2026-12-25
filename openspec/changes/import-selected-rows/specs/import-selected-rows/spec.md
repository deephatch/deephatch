## ADDED Requirements

### Requirement: Choose eligible examples

The sample preview SHALL allow keyboard selection of one or more available rows from one source and display the count before adding anything.

#### Scenario: Choose a subset

- **WHEN** a user checks available rows or chooses Select all eligible
- **THEN** review-only, unsupported and previously added rows remain unavailable
- **AND** the user may clear the selection or explicitly confirm it

### Requirement: Atomic session update

The native host SHALL accept only a current single-use preview and one to four distinct available ordinals. It SHALL apply the entire selection in one session snapshot or add nothing.

#### Scenario: Successful confirmation

- **WHEN** every requested item validates and the batch fits
- **THEN** all copies become editable together and only their corresponding source rows become consumed
- **AND** previous revisions and selections are invalidated and the first chosen copy opens masked

#### Scenario: Partial failure or overflow

- **WHEN** any row is invalid, repeated, unavailable or would exceed capacity
- **THEN** no selected item is published and existing edit revisions and consumption history are unchanged
- **AND** a matched confirmation token cannot be retried

#### Scenario: Stale confirmation

- **WHEN** a preview is superseded, the session locks or the collection changes
- **THEN** a prior confirmation cannot add any rows
