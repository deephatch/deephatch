## ADDED Requirements

### Requirement: Exact synthetic revision

The standalone SQLite proof SHALL permit an edit only when the exact revision of the active personal Secure Note for the expected owner matches at update time. Success SHALL advance the revision and preserve metadata and all neighbors.

#### Scenario: Two competing connections

- **WHEN** two independent writers read the same revision before either starts its transaction
- **THEN** exactly one commits its own opaque body and advances the revision
- **AND** the other receives a refusal without mutation

#### Scenario: Repeated or regressing time

- **WHEN** the clock is equal to or earlier than the current revision
- **THEN** a valid edit advances by one microsecond or refuses if the token is exhausted

#### Scenario: Invalid target or token

- **WHEN** a request references another owner, an organization, a deleted or missing item, another type, or an invalid or unequal revision
- **THEN** no item or owner counter changes

### Requirement: Transactional failure

The synthetic proof SHALL roll back both the item edit and its owner counter on statement or commit failure. It SHALL use temporary storage and opaque synthetic values only.

#### Scenario: Failure between effects or at commit

- **WHEN** a database fault occurs after the item update or during commit
- **THEN** the caller receives an error and a fresh connection sees the original state
