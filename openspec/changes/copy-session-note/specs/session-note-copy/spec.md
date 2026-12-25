## ADDED Requirements

### Requirement: Copy a temporary note explicitly

The sample editor SHALL offer Save as copy only for a selected, editable temporary Secure Note. A successful copy SHALL preserve the original and create a new temporary ID with the proposed title and body.

When both save actions are available, the editor SHALL require explicit activation of Save changes or Save as copy. Enter in the title field SHALL dispatch neither operation.

#### Scenario: Correct a rejected copy title with the keyboard

- **WHEN** the editor returns focus to the title after rejecting a matching title
- **THEN** pressing Enter there leaves the original and draft unchanged, including after the user corrects the title
- **AND** keyboard activation of either save button dispatches only its chosen operation

#### Scenario: Copy a note imported from an example

- **WHEN** the person chooses Save as copy with a valid different title and current revision
- **THEN** the new note is selected with details hidden, the original stays editable and the import row remains consumed

#### Scenario: Lock

- **WHEN** the session locks
- **THEN** the copy and original temporary note disappear and their edit handles expire

### Requirement: Reject invalid or replayed requests

The owner SHALL require a current selected revision, a title distinct after trimming and ASCII case folding, a valid body and available capacity. A matching revision SHALL be consumed even when validation fails.

#### Scenario: Rejected request

- **WHEN** the title matches the original, the body is invalid, the record is another type or the vault is full
- **THEN** neither a copy nor a replacement is published and replay cannot reuse the matching revision

#### Scenario: Read-only client

- **WHEN** the client is built for live browsing or read-only search
- **THEN** the copy command is absent
