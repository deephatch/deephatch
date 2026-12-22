## ADDED Requirements

### Requirement: Bounded synthetic sync projection

The offline projection SHALL accept only the designated synthetic account's sync shape, bounded to 64 KiB and 1–32 distinct personal, active items. It SHALL reject ambiguous or unsupported state and validate the framing and size of every encrypted field selected for SDK consumption.

#### Scenario: A sync body contains a mix of supported item kinds

- **WHEN** a bounded sync body contains personal Secure Notes and recognized unsupported item kinds
- **THEN** the projection preserves each exact wire item ID and encrypted title, extracts Secure Note bodies, and retains any encrypted item keys

#### Scenario: Any item or account is invalid

- **WHEN** the account or organization state is unsupported, the input has duplicate JSON keys or IDs, an item has an unknown type, or any selected field is malformed or out of bounds
- **THEN** the projection returns only a categorized failure and exposes no items

### Requirement: Native read with the pinned SDK

The offline probe SHALL use validated fixture unlock material and the pinned SDK to decrypt every projected title and Secure Note body before handing the complete collection to the native owner. Details for recognized unsupported items SHALL expose only the ID, title, and kind.

#### Scenario: Multiple items decrypt successfully

- **WHEN** a valid synthetic collection contains matching titles and Unicode
- **THEN** the native owner can search by title, select distinct items by stable ID, preserve Unicode, and return the selected detail

#### Scenario: A key or selected field fails SDK processing

- **WHEN** the pinned SDK cannot unwrap the user or item key or decrypt a selected field
- **THEN** the native owner receives no collection

#### Scenario: The owner locks after browsing

- **WHEN** the native owner locks after publishing access to the collection
- **THEN** the prior permit, search request, and selection can no longer publish list, search, or detail results
