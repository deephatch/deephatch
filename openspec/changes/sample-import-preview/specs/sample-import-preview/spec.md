## ADDED Requirements

### Requirement: Fixed native preview

The sample SHALL allow only the embedded synthetic 1PUX and Bitwarden JSON sources and SHALL return one bounded, value-free decision per source record.

#### Scenario: Reviewing a source

- **WHEN** a user previews either fixture
- **THEN** the preview contains only source ordinals, item kinds, proposed decisions and omission codes with no free text, original identifiers, credentials or note bodies

#### Scenario: Incomplete or ambiguous input

- **WHEN** projected keys repeat, a type conflicts with its payload, bounds are exceeded or several notes qualify
- **THEN** the sample returns a fixed error and no partial result

### Requirement: Restricted handoff

The sample SHALL offer a separate explicit native handoff that revalidates the chosen fixture and returns exactly one eligible Secure Note for session use.

#### Scenario: Requesting the eligible note

- **WHEN** the caller requests a note from either built-in example
- **THEN** only the validated title and body of the single eligible note are returned and no review or unsupported row contributes values

#### Scenario: No eligible note

- **WHEN** no candidate qualifies
- **THEN** the handoff fails without creating an item or writing to any server
