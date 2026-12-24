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
