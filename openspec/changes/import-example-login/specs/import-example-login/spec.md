## ADDED Requirements

### Requirement: Closed sample Login selection

Each source SHALL provide seven value-free decisions, retaining the original six and adding only one eligible Login at ordinal seven. The handoff SHALL preserve the title, inert website, username and password exactly.

#### Scenario: Complete Login

- **WHEN** the active session confirms ordinal seven with a fresh preview for that source
- **THEN** the host adds one temporary sample Login with details hidden and consumes only that source and ordinal until lock

#### Scenario: Incomplete or ambiguous record

- **WHEN** a Login is incomplete, has additional losses, has ambiguous credentials or cannot be represented by the editor
- **THEN** the decoder returns no eligible copy of that Login and discloses no field values

#### Scenario: Replayed selection

- **WHEN** a caller reuses a token or selects an already added Login from the same source
- **THEN** no duplicate is inserted even after editing or removing that copy

### Requirement: Sign-in guidance

Each Login decision SHALL include static guidance about separately checking access when using OTP or passkeys without claiming detection or transfer of any additional factor.

#### Scenario: Inspecting the preview

- **WHEN** the user reviews either source
- **THEN** both blocked and eligible Login rows carry that guidance without revealing credential values
