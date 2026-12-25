## ADDED Requirements

### Requirement: Manual hosted SDK checks

The repository SHALL isolate synthetic SDK qualification in a manual read-only workflow on protected main without credentials for a vault, persisted checkout credentials, shared build caches, uploaded artifacts or changes to required CI.

#### Scenario: Untrusted or automatic trigger

- **WHEN** a pull request opens, a push occurs or an operator selects a ref other than protected main
- **THEN** the qualification job does not run

#### Scenario: Supported host coverage

- **WHEN** the workflow runs on the canonical repository's protected main commit
- **THEN** Linux, macOS and Windows run locked offline synthetic-client library tests
- **AND** Linux and macOS compile the private native debug client, with an additional Quick Access build on macOS
- **AND** no job launches a client, invokes live fixture tests or publishes a binary

### Requirement: SDK source and graph checks

Qualification SHALL require the reviewed fork revision before Cargo fetch and reject a selected graph with Chrono, absent SDK dependencies, missing p521 or any p521 version other than 0.14.1 before testing or compiling it.

#### Scenario: Unapproved SDK origin

- **WHEN** a direct SDK entry or either consumer lock references an unapproved source or revision
- **THEN** qualification fails before fetching Cargo dependencies

#### Scenario: Dependency regression

- **WHEN** a locked host and feature graph includes Chrono or a different p521 version
- **THEN** qualification fails before that graph's test or build
