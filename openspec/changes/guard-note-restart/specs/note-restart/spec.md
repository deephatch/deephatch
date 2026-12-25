## ADDED Requirements

### Requirement: Persist only unresolved status

The synthetic Unix editor SHALL synchronize a single pending byte before returning a dispatch and SHALL store no request content, identifiers or digests.

#### Scenario: Interrupted dispatch

- **WHEN** a process exits after dispatch without terminal proof
- **THEN** the next owner blocks further saves until explicit trusted resolution of its pending case
- **AND** the owner cannot reconstruct or resend the draft

#### Scenario: Matching completion

- **WHEN** the exact attempt reaches definitive conflict or verified successful readback
- **THEN** the owner synchronizes an idle byte before reporting completion
- **AND** a delayed result from another attempt cannot clear the current block

### Requirement: Fail closed on invalid state

The driver SHALL initialize only at first use and SHALL require exclusive reopen thereafter with no memory-only fallback.

#### Scenario: State unavailable

- **WHEN** state is missing, malformed, already locked or cannot be synchronized
- **THEN** the editor cannot issue a dispatch or confirm a save through the failed transition

### Requirement: Bound synthetic note text

The editor SHALL reject control characters other than line feed and horizontal tab in original and changed bodies.

#### Scenario: Control character in a draft

- **WHEN** an otherwise valid body includes a carriage return or escape character
- **THEN** that body cannot be dispatched
