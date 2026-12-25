## ADDED Requirements

### Requirement: Enforce capabilities before synthetic dispatch

A fresh preflight SHALL be insufficient to authorize an in-place edit. The owner SHALL require exact atomic revision enforcement for edits, separate explicit permission for creation and a qualified synthetic backend for either operation.

#### Scenario: Capability evidence is missing or insufficient

- **WHEN** an approved change passes preflight with default, unknown, malformed or pinned Vaultwarden capabilities
- **THEN** no intent leaves the owner and the operation cannot retry or change type

#### Scenario: Independent creation gate

- **WHEN** the synthetic fixture permits only creation and creation is explicitly enabled
- **THEN** one new item can be requested without a target revision and in-place edits remain blocked

### Requirement: Handle a post-preflight race

The atomic synthetic fixture SHALL reject an edit whose expected revision no longer equals the current revision at commit. The owner SHALL treat a matching stale response as terminal conflict.

#### Scenario: Two authorized writers finish preflight before either commits

- **WHEN** one writer commits and advances the target revision by one microsecond
- **THEN** the other writer cannot overwrite it or retry on a later acknowledgement
- **AND** separate detail and full reads confirm the winning change and an unchanged neighbor
