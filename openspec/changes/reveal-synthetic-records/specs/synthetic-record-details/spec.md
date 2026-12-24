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
