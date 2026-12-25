## ADDED Requirements

### Requirement: Restrict record creation to the offline sample

The focused offline sample SHALL validate typed card and identity inputs in native code and publish only a new ID. Creation SHALL be unavailable in the default preview and live fixture.

#### Scenario: Create a synthetic card
- **WHEN** a user submits a fictional holder, four digits and a valid month and year
- **THEN** the sample prefixes twelve zeros and keeps details hidden until explicit reveal

#### Scenario: Create a synthetic identity
- **WHEN** a user submits names and a valid invented alias
- **THEN** the sample appends the fixed example.invalid domain and keeps details hidden until explicit reveal

#### Scenario: Validation fails
- **WHEN** a request contains unknown fields, invalid data or would exceed 25 items
- **THEN** the active snapshot remains unchanged

### Requirement: Bound draft and item lifetime

The sample SHALL discard type-specific drafts on type change and all drafts and created entries on lock.

#### Scenario: Late reply
- **WHEN** a create completes after a lock
- **THEN** the result cannot select or reveal any item in a later session

### Requirement: Invalidate pending imports on creation

Every successful sample creation SHALL invalidate pending import confirmations bound to the previous collection.

#### Scenario: Record added after preview
- **WHEN** a card or identity is added after a sample import preview
- **THEN** the previous confirmation is rejected and a fresh preview can be requested
