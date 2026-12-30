## ADDED Requirements

### Requirement: Rehearse one archive privately

The standalone inventory SHALL process one bounded archive from standard input or a built-in example, using the existing planner without extracting files, accessing a service or writing vault records.

#### Scenario: The owner tries the example

- **WHEN** the command receives only `--sample`
- **THEN** it reports seven items, six needing review and zero migrated

#### Scenario: The archive contains private fields and attachments

- **WHEN** the command receives only `--stdin` and a supported archive with at least one recognized item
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

### Requirement: Distinguish an inconclusive inventory

The CLI SHALL withhold a zero-item inventory while preserving the planner's support for empty archives.

#### Scenario: An empty array or misplaced records yield no recognized items

- **WHEN** the planner counts no active, archived or trashed items
- **THEN** the command emits no JSON, returns exit 6 and prints a fixed inconclusive diagnostic without source data

#### Scenario: Every item lacks candidate fields

- **WHEN** a supported inventory contains only a trashed item with an unknown category
- **THEN** the command succeeds and counts that item

### Requirement: Withhold partial counts from mixed hierarchies

Preview, review and planning SHALL reject an otherwise positive inventory with a nonempty `accounts`, `vaults` or `items` array directly on an incorrect hierarchy level. The checked levels are export, account, vault and item.

#### Scenario: A valid item coexists with misplaced items

- **WHEN** one properly nested item appears alongside 999 items at the export or account level
- **THEN** the CLI returns exit 4 with a fixed diagnostic and no inventory

#### Scenario: A hierarchy key occurs twice

- **WHEN** a direct hierarchy key repeats, even with an equivalent escaped spelling
- **THEN** validation rejects the ambiguous input

#### Scenario: An extension uses similar field names

- **WHEN** unrelated metadata contains nested hierarchy names or a misplaced key holds a single scalar or empty array
- **THEN** the additional check leaves the valid inventory unchanged
