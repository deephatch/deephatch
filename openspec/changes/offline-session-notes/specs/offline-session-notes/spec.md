## ADDED Requirements

### Requirement: Bound creation to the unlocked offline sample

The offline sample SHALL accept a new Secure Note only from its focused ready packaged window with a current session. The default shell and live client SHALL expose no creation command.

#### Scenario: Invalid or unauthorized creation

- **WHEN** a stale caller submits a note or a request contains unexpected fields, blank text, prohibited controls, a title over 128 UTF-8 bytes or a body over 8,192 UTF-8 bytes
- **THEN** the native owner rejects it without modifying the collection

#### Scenario: Full sample

- **WHEN** a request would exceed 25 total items
- **THEN** creation fails without dropping existing notes

### Requirement: Search and revoke session additions

The sample SHALL explain the temporary lifetime before creation and SHALL use the existing title search, ID selection and explicit reveal flow.

#### Scenario: Duplicate title

- **WHEN** a valid note shares another title
- **THEN** the new item has a distinct native ID and the renderer selects it with its body hidden
- **AND** search summaries expose no note body

#### Scenario: Lock during creation or editing

- **WHEN** the vault locks during drafting, creation or browsing
- **THEN** the renderer clears drafts and displayed content and ignores stale responses
- **AND** a fresh unlock starts with only the original fixture
