## ADDED Requirements

### Requirement: Use closed temporary schemas

The sample SHALL offer 17 additional named temporary forms. Each SHALL accept only its ordered schema and use native labels. The editor SHALL mask designated sensitive inputs, keep all details hidden until requested and retain the existing temporary edit and removal checks.

#### Scenario: Complete form

- **WHEN** a person supplies the required fictional values and a valid title
- **THEN** the sample stores a temporary item with its own kind and returns only summary information in search
- **AND** explicit reveal displays the exact labeled values in schema order

#### Scenario: Invalid or changed shape

- **WHEN** a request supplies extra properties, a wrong field count, an invalid value or a different kind on edit
- **THEN** no invalid item is published and the original collection remains intact

#### Scenario: Lock during editing

- **WHEN** the sample locks
- **THEN** temporary records and drafts disappear and old revisions cannot publish changes

### Requirement: Separate metadata from usable credentials

Document, Crypto Wallet, Medical Record and SSH Key SHALL expose only their two designated metadata fields. No added form SHALL offer generator, file or authentication operations.

#### Scenario: Attempting to attach material

- **WHEN** a metadata form receives a third value or an additional property for key material, clinical data or an attachment
- **THEN** the native owner rejects the request

### Requirement: Keep transfer and creation independent

The guide SHALL distinguish session creation from transfer for all 22 named categories. Custom and Unknown SHALL remain unavailable for creation. Crypto Wallet SHALL remain without a verified source identifier.

#### Scenario: A new category is created while a preview is pending

- **WHEN** any of the 17 new forms succeeds
- **THEN** the previous preview cannot authorize insertion and a fresh preview still offers only the original four import types
