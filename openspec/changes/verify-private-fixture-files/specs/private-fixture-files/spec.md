## ADDED Requirements

### Requirement: Read only private fixture files

The Unix synthetic client and its local verifier SHALL open only the dedicated fixed inputs through checked directory descriptors, refuse links and unsafe ownership or modes, and validate the opened regular file before and after bounded reads.

#### Scenario: Fixture directory replaced

- **WHEN** the fixture path is replaced after opening the fixture directory
- **THEN** a read uses the held directory or fails without reading the replacement

#### Scenario: Unsafe or invalid input

- **WHEN** a component is a symlink, a private directory is shared, or the file is hardlinked, empty, oversized or differs from its inspected identity
- **THEN** the reader returns no bytes to its caller

### Requirement: Isolate password access

The ordinary debug client SHALL use only the fixed CA reader. The password-file method SHALL compile only in developer smoke builds and integration tests.

#### Scenario: Normal unlock

- **WHEN** the ordinary client requests its fixture CA
- **THEN** it accepts at most 16384 bytes and requires user password entry

#### Scenario: Smoke unlock

- **WHEN** the smoke-only sentinel is accepted
- **THEN** the reader uses at most 1025 password file bytes in a zeroizing buffer before existing UTF-8, newline and password length checks
