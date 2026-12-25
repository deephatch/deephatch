## ADDED Requirements

### Requirement: Pin a single reviewed SDK source

Every synthetic SDK consumer SHALL resolve all Bitwarden packages from the same full DeepHatch fork revision. The default preview SHALL remain SDK-free.

#### Scenario: Lockfile or manifest drifts

- **WHEN** a direct pin changes source, revision or default-feature policy or a locked SDK package uses another source
- **THEN** the offline source tests reject the change

### Requirement: Preserve dependency evidence

The inventory SHALL report the fork source and distinguish metadata paths from the active dependency checks.

#### Scenario: Chrono is still visible in metadata

- **WHEN** an optional Chrono path appears in the desktop metadata
- **THEN** the report identifies its path and the review records active trees separately
- **AND** the development probe and OTP findings remain visible until separately resolved
