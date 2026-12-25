## ADDED Requirements

### Requirement: Authorize temporary edits

The offline sample SHALL issue an edit draft and one-use revision only for the selected item created in this session. Built-in items and live accounts SHALL remain read-only.

#### Scenario: Replaced or canceled draft
- **WHEN** the draft is canceled, replaced, searched away from or locked
- **THEN** the previous revision cannot update or delete an item

#### Scenario: Stale selection
- **WHEN** a different collection replaces the original snapshot
- **THEN** old selections cannot authorize a mutation even with matching item IDs

### Requirement: Preserve type and source

The sample SHALL reuse creation validation, preserve identity and kind on save, require explicit confirmation before removal, refresh title search and revoke pending previews on successful changes.

#### Scenario: Confirmed removal of an imported copy
- **WHEN** a user confirms removal of an imported session note
- **THEN** the copy disappears from search, the source remains unchanged and that source stays consumed for the session

#### Scenario: Invalid update
- **WHEN** a request changes kind or includes invalid fields
- **THEN** no changed collection is published and a matching revision cannot be replayed
