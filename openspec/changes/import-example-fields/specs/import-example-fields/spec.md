## ADDED Requirements

### Requirement: Select one embedded record

The sample SHALL expose six value-free decisions for each embedded source. Only the complete Secure Note, Credit Card and Identity examples SHALL be eligible for individual session use.

#### Scenario: Choosing a complete example

- **WHEN** a native caller selects a source and one eligible ordinal
- **THEN** revalidation returns only that typed example and its supported fields reconstruct the original synthetic values exactly

#### Scenario: Choosing a blocked or missing row

- **WHEN** the caller selects a review-only, inactive, incomplete, unsupported or absent row
- **THEN** lookup fails without returning another item or writing data

### Requirement: Closed representation

The sample SHALL reject ambiguous structured examples or loss of information and SHALL leave general archive eligibility unchanged.

#### Scenario: Extra fields or irreversible conversion

- **WHEN** a structured example contains an unexpected property, additional loss, duplicate identifier or unrepresentable value
- **THEN** no eligible session item is produced from that example and no input value is disclosed by the failure

### Requirement: Confirm one eligible row

The import dialog SHALL initially select nothing and SHALL offer only eligible, unconsumed rows. Each confirmation SHALL match the current active session, source, one-use preview token and eligible ordinal. Each successful addition SHALL consume only that source and ordinal until lock.

#### Scenario: Independent additions

- **WHEN** a user adds a card and opens the same source again
- **THEN** the card is marked as added and the note and identity remain available if unused

#### Scenario: Replayed or stale request

- **WHEN** a confirmation uses a consumed or replaced preview or a previously added ordinal
- **THEN** the owner rejects the request without inserting another copy

#### Scenario: A copy changes or is removed

- **WHEN** a user edits or deletes an imported copy
- **THEN** that pair remains consumed and pending confirmations become invalid

#### Scenario: Lock and unlock

- **WHEN** a user locks and starts a fresh session
- **THEN** all copies and selections are cleared and a fresh preview can offer all three eligible rows again
