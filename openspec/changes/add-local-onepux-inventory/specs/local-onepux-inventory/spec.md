## ADDED Requirements

### Requirement: Rehearse one archive privately

The standalone inventory SHALL process one bounded archive from standard input or a built-in example, using the existing planner without extracting files, accessing a service or writing vault records.

#### Scenario: The owner tries the example

- **WHEN** the command receives only `--sample`
- **THEN** it reports seven items, six needing review and zero migrated

#### Scenario: The archive contains private fields and attachments

- **WHEN** the command receives only `--stdin` and a supported archive
- **THEN** it emits only fixed-key aggregate counts across the full inventory, including provisional field matches, review findings and zero migrations
- **AND** neither stream includes source values, names, paths or row identifiers

### Requirement: Fail closed on rejected input

The command SHALL retain existing planner limits and report fixed failures without echoing arguments or input.

#### Scenario: The owner supplies an oversized archive

- **WHEN** standard input exceeds the archive cap
- **THEN** the command passes at most the cap plus one byte to the planner, reports a limit failure and emits no inventory

#### Scenario: The archive is malformed or an argument is unexpected

- **WHEN** the command rejects the archive or invocation
- **THEN** it emits no inventory and returns a nonzero status with a fixed diagnostic

#### Scenario: The output pipe closes

- **WHEN** the consumer closes its pipe before the command can send the inventory
- **THEN** the command reports a fixed operational failure and exits with status 5
