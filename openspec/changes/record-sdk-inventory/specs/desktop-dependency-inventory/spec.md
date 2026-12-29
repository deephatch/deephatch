## ADDED Requirements

### Requirement: Provide repeatable dependency metadata

The developer tool SHALL collect offline locked metadata for the default, live and quick profiles on macOS ARM64, Linux x86-64 GNU and Windows x86-64 MSVC.

#### Scenario: All dependencies are locally available

- **WHEN** verification runs against the checked-in manifests and lockfiles
- **THEN** it compares all nine projections, including sources, versions, features, declarations and graph fingerprints
- **AND** it emits no workstation paths or raw Cargo IDs

#### Scenario: Evidence is incomplete

- **WHEN** metadata is unavailable or a source is outside the reviewed set
- **THEN** the command exits unsuccessfully without publishing a partial projection

### Requirement: Scope the evidence

The inventory SHALL represent declared Cargo metadata only.

#### Scenario: Metadata includes an inactive optional package

- **WHEN** an optional dependency appears in a review path
- **THEN** the documented verification procedure distinguishes metadata from the active normal and build dependency tree

### Requirement: Compare Mac Quick Access notice evidence

The separate developer check SHALL compare the locked offline Apple Silicon Quick Access normal and build graph with the pinned external notice index without publishing private paths or documents.

#### Scenario: Existing evidence matches

- **WHEN** the active packages, recorded inputs and referenced documents match
- **THEN** the check reports aggregate counts including outstanding gaps without authorizing distribution

#### Scenario: Evidence changed or missing

- **WHEN** a package differs, a referenced document changes or a required input is unavailable
- **THEN** the check exits unsuccessfully with a fixed diagnostic
