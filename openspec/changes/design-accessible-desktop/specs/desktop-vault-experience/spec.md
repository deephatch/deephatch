## ADDED Requirements

### Requirement: DX01 First success

The client SHALL distinguish disconnected preview, disposable sample, locked account and connected sessions and expose only authorized actions.

#### Scenario: Opening the default preview

- **WHEN** the unconfigured packaged shell opens
- **THEN** it shows Vault locked and No vault is connected without a credential field or server operation

#### Scenario: Starting a qualified account

- **WHEN** a supported server is selected
- **THEN** a user can verify the destination before credentials and can return to correct it

### Requirement: DX02 Private retrieval

Search SHALL match its stated scope, distinguish absence from error and exclude secrets and concealed fields. A result SHALL require deliberate activation.

#### Scenario: Near matches

- **WHEN** two logins have the same title
- **THEN** the user can inspect authorized context before copying and navigation alone releases no secret

#### Scenario: Stale selection

- **WHEN** a replacement query starts
- **THEN** the old detail and actions disappear and late responses cannot replace newer results

### Requirement: DX03 Explicit use

The client SHALL keep copy, reveal and website launch separate and reflect native outcomes.

#### Scenario: Copy rejected

- **WHEN** the platform refuses the write
- **THEN** a recoverable message appears without a success state or reveal

#### Scenario: Copy accepted

- **WHEN** a masked field is copied successfully
- **THEN** the value stays masked and cleanup language reflects actual policy without claiming history removal

### Requirement: DX04 Session transitions

Every presentation SHALL honor native revocation and clear sensitive presentation state including accessible descriptions.

#### Scenario: Lock during pending work

- **WHEN** a lock occurs in a dialog with a late callback
- **THEN** only the locked surface remains and no stale message or focus is published

#### Scenario: Shortcut conflict

- **WHEN** Quick Access cannot register
- **THEN** the visible in-app fallback remains operable and reports the conflict

### Requirement: DX05 Authoring

The client SHALL distinguish suggestion, draft, confirmed save, conflict and uncertain completion.

#### Scenario: Suggestion dismissed

- **WHEN** a user cancels a generated suggestion
- **THEN** the original draft remains intact within the authorized session

#### Scenario: Ambiguous write

- **WHEN** confirmation cannot be verified
- **THEN** the user gets a review path without silent resubmission or success

#### Scenario: Confirmed sample save

- **WHEN** a sample login is confirmed
- **THEN** the user can retrieve it and understands that the website and server were unchanged

### Requirement: DX06 Import reconciliation

Import SHALL preview eligibility, destination and losses before confirmation and reconcile verified outcomes by row.

#### Scenario: Mixed batch

- **WHEN** a reviewed sample includes three new, one prior, two omitted and one blocked row
- **THEN** seven unique outcomes reconcile to the four counts with an explanation for the blocked row

#### Scenario: Missing receipt

- **WHEN** the reply is inconsistent
- **THEN** no success or automatic replay occurs and review is available

### Requirement: DX07 Authority and recovery

The interface SHALL reflect permissions, supported item types and sync freshness.

#### Scenario: Read-only item

- **WHEN** a user opens an item without write permission
- **THEN** the reason is visible and edit or delete cannot dispatch

#### Scenario: Disconnected

- **WHEN** sync fails after a previous success
- **THEN** the last confirmed update remains distinct from the failed attempt and retry is available

#### Scenario: Permanent deletion

- **WHEN** a user requests irreversible deletion
- **THEN** a separate prompt identifies scope with cancel initially focused and cancellation leaves the record intact



### Requirement: DX08 Coordinated desktop views

The main vault SHALL expand a selected record inline. Quick Access SHALL start with a fresh search and require explicit item activation before offering credential actions.

#### Scenario: Open the selected match in the vault

- **WHEN** a user chooses View in vault from an authorized Quick Access selection
- **THEN** the main vault expands the same item with its secret concealed and without performing a copy

#### Scenario: Leave Quick Access

- **WHEN** the user returns to the vault in the same authorized session
- **THEN** the previous vault context may resume only if still valid and every secret remains masked
