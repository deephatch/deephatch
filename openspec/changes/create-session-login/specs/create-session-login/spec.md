## ADDED Requirements

### Requirement: Offline Login creation and display

The offline sample SHALL allow session-only Login creation using bounded fictional details. The website SHALL remain inert and passwords SHALL be masked during entry and editing. The live client SHALL remain read-only.

#### Scenario: Creating a Login

- **WHEN** the user adds a valid temporary Login
- **THEN** the result includes only an ID, title and sample kind in title search
- **AND** only explicit reveal displays the website, username and password together

#### Scenario: Rejecting an invalid draft

- **WHEN** a draft includes a full site URL, control characters, unrecognized fields or OTP material
- **THEN** the draft is rejected without publishing a new record or changing an existing one

### Requirement: Selection and session isolation

The host SHALL require a current session, selection and single-use edit revision for changes, preserve item type and require explicit deletion confirmation.

#### Scenario: Changing or removing a temporary Login

- **WHEN** the user saves edits or confirms removal
- **THEN** the prior selection and revision cease to authorize access
- **AND** lock discards temporary records, drafts and revealed details

#### Scenario: Matching a built-in Login

- **WHEN** a temporary Login duplicates the built-in title and details
- **THEN** the temporary Login cannot access the optional code provider
- **AND** the built-in Login remains immutable
