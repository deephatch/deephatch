## ADDED Requirements

### Requirement: Create a standalone temporary password

The sample SHALL accept a title and exactly one synthetic password using the same limits as a Login password. It SHALL offer the existing generator and SHALL exclude username and website fields from this shape.

#### Scenario: Creating a Password

- **WHEN** a person saves a valid fictional Password
- **THEN** the sample selects a temporary item with its password hidden and its title searchable
- **AND** explicit reveal shows only one Password field

#### Scenario: Invalid shape

- **WHEN** a request includes Login metadata, an empty or whitespace-only password, control characters or an oversized value
- **THEN** the owner rejects it without adding an item

### Requirement: Preserve temporary item boundaries

The sample SHALL use the existing selection-bound one-use revision for edits and removal and SHALL discard temporary Passwords on lock.

#### Scenario: Editing and hiding

- **WHEN** a person edits a Password and saves a replacement value
- **THEN** the detail returns to a masked state and a stale revision cannot replace the value again

#### Scenario: Ending the session

- **WHEN** the sample locks while a draft or suggestion is visible
- **THEN** both disappear and the next session contains no previous temporary Passwords

### Requirement: Keep import eligibility separate

The migration guide SHALL distinguish session-only Password creation from unsupported transfer.

#### Scenario: Viewing either import source

- **WHEN** a person checks the Password category
- **THEN** the guide shows masked viewing, session-only creation and no transfer
- **AND** standalone Passwords cannot be added from any preview row
