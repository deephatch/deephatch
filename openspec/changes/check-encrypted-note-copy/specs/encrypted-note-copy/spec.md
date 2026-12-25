## ADDED Requirements

### Requirement: Isolate encrypted publication

The developer test SHALL persist only ciphertext, preserve the original bytes and prevent a second publication attempt on an uncertain result.

#### Scenario: Acknowledgement lost

- **WHEN** the worker saves a copy and loses acknowledgement
- **THEN** a repeat attempt cannot publish another file and the original remains byte-identical

### Requirement: Verify independently after restart

Each fresh reader SHALL receive the temporary wrapping key through stdin and verify distinct item keys, distinct identifiers and exact supported contents.

#### Scenario: Identical titles

- **WHEN** two synthetic notes share a Unicode title
- **THEN** the reader verifies both records by their expected identities and contents and cannot substitute one for the other
