## ADDED Requirements

### Requirement: Generate only the fixed public sample

The opt-in native adapter SHALL use the pinned Bitwarden SDK with a fixed public example and no caller input. It SHALL expose only a six-digit display code and exclusive Unix expiry in milliseconds. It SHALL omit the seed from renderer data, search, diagnostics and clipboard.

#### Scenario: Current period
- **WHEN** the adapter generates a valid result within a single thirty-second period
- **THEN** all six digits, including leading zeros, are preserved and expiry is the next period boundary

#### Scenario: Unusable result
- **WHEN** the SDK fails, the clock is outside the supported range or generation spans rollback or expiry
- **THEN** the adapter returns no code

### Requirement: Keep generation isolated

The adapter SHALL require explicit feature activation and keep the existing desktop and ordinary sample manifests free of the new dependency.

#### Scenario: Default dependency graph
- **WHEN** the adapter is built with default features
- **THEN** no Bitwarden SDK package is selected
