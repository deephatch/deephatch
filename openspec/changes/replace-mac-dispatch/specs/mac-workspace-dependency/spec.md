## ADDED Requirements

### Requirement: Preserve the existing Mac observer

The local host and Quick Access SHALL retain the existing power notification subscriptions and session revocation semantics while replacing the legacy dispatch dependency with the existing dispatch2 version.

#### Scenario: Reviewed wrapper is selected

- **WHEN** either optional Mac profile resolves its workspace observer
- **THEN** it selects the reviewed local copy and dispatch2 0.3.1 without dispatch 0.2.0
- **AND** the default desktop and non-Mac graphs exclude the local observer

#### Scenario: Legacy dispatch returns

- **WHEN** a desktop lock or an active hosted SDK graph includes the legacy dispatch package
- **THEN** the corresponding dependency check fails

### Requirement: Verify upstream source and notice

The repository SHALL preserve upstream attribution and check the local modifications against the identified nsworkspace 0.2.0 source.

#### Scenario: Unreviewed changes to the wrapper

- **WHEN** the documented manifest, queue, import and unsafe-block edits are reversed in memory
- **THEN** the original Rust sources, manifest and MIT license must match their recorded upstream checksums
- **AND** any additional Rust source fails the check
