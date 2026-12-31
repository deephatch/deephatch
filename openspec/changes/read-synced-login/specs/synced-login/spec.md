## ADDED Requirements

### Requirement: Read only supported encrypted synthetic Logins

The local client SHALL keep its default five-item policy and require explicit opt-in for additional personal Login ciphers. It SHALL require exact unrestricted metadata and SDK authentication before exposing any Login fields.

#### Scenario: Unsupported or malformed data

- **WHEN** a personal Login lacks permission or carries an unsupported extension
- **THEN** no credential fields are projected and the item is unavailable for reveal
- **AND** invalid scope, reprompt or failed authentication of a supported field rejects the collection

### Requirement: Explicit reveal with current selection

The client SHALL search titles only and SHALL display the three credentials as inert text only after an explicit reveal for the current selection and session.

#### Scenario: Duplicate titles and late results

- **WHEN** the user selects one of two matching titles and requests reveal
- **THEN** only the selected ID can supply details
- **AND** hiding, changing selection or locking removes visible fields and discards late results
