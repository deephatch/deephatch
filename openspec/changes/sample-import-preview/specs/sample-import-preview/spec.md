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

### Requirement: Opt-in, session-bound sample import

The offline import wrapper SHALL require a focused ready document, current unlocked session and matching most recent preview before adding a note. Each source SHALL contribute at most one note per session.

#### Scenario: Source switched or preview replaced

- **WHEN** a caller confirms using a stale preview token or selects another source for confirmation
- **THEN** the owner rejects the request and leaves the collection unchanged

#### Scenario: Repeated confirmation

- **WHEN** a caller repeats a successful confirmation or previews the same source again in the current session
- **THEN** no second copy can be added and the new preview reports the source as already imported

#### Scenario: Lock after import

- **WHEN** the owner locks and a new session starts
- **THEN** added notes are absent, previous preview tokens are invalid and a new preview can authorize the source again
