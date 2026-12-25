## ADDED Requirements

### Requirement: Authenticate supported record fields

The synthetic client SHALL authenticate every projected card or identity value using the item's SDK key and reject the whole collection on malformed framing, failed authentication or invalid projected values.

#### Scenario: A field belongs to a different key
- **WHEN** a valid collection contains a card number or identity email encrypted under a different key
- **THEN** no collection is published

### Requirement: Restrict details to a selected reveal

The desktop demo SHALL keep field values out of summaries and search. An explicit reveal for a current selection SHALL return an empty note and a list of allowlisted label and value pairs with each value limited to 512 UTF-8 bytes.

#### Scenario: Selection expires
- **WHEN** a search replaces the results or a lock revokes the session
- **THEN** the previous selection can no longer reveal details and displayed values are cleared

#### Scenario: Live record contains no supported fields
- **WHEN** a user reveals an empty synced card or identity
- **THEN** the renderer shows an empty state without substituting offline examples

#### Scenario: Authenticated offline records reach the native response
- **WHEN** the offline SDK proof decrypts a populated Card and Identity with distinct synthetic values and selects each by its title search result
- **THEN** the same native reveal projection used by the desktop returns the exact six Card and ten Identity label and value pairs for their respective selections
- **AND** a missing selection, a different selected ID or a revoked permit returns no response

#### Scenario: No synthetic fallback for absent details
- **WHEN** an authenticated offline record has only missing, null or encrypted-empty fields
- **THEN** the native response has an empty field list even if the record matches an offline example's title and ID

#### Scenario: Local Vault distinguishes empty records from reveal failures
- **WHEN** a local Card or Identity reveal succeeds with an empty field list
- **THEN** the status states that no supported fields were returned and names DeepHatch Native Demo for filled examples
- **AND** hiding or locking removes the guidance and leaves no field values in the document
- **AND** a subsequent reveal failure stays masked and offers a retry without showing the empty-record guidance
