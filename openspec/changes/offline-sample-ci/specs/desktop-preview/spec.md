## ADDED Requirements

### Requirement: Hosted offline sample regressions

The Ubuntu desktop job SHALL test the native demo and sample import host independently, check formatting of the separate wrapper, test its synthetic mappings and build the ordinary sample import executable using pinned Rust and locked dependencies. The desktop matrix SHALL retain its synthetic IPC renderer tests.

#### Scenario: Hosted Linux desktop check

- **WHEN** the existing locked WebView checks succeed
- **THEN** the job fetches the locked Linux graphs before running the sample tests and build offline, without starting the sample GUI or using live vault credentials

#### Scenario: Broken sample behavior

- **WHEN** a sample test, formatting check or ordinary wrapper build fails
- **THEN** the required Ubuntu desktop check fails
