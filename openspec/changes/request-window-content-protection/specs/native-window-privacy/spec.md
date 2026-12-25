## ADDED Requirements

### Requirement: Request capture protection at vault window creation

The native sample and Local Vault hosts SHALL request content protection when constructing the guarded main window without granting renderer control of window protection.

#### Scenario: Launch a vault window

- **WHEN** either host constructs its deferred main window
- **THEN** its configuration has `contentProtected` set to boolean true
- **AND** renderer permissions remain limited to listening and unlistening for events

#### Scenario: Capture exclusion is unavailable

- **WHEN** a platform or capture method ignores the request
- **THEN** the existing masking, reveal and locking behavior still applies
- **AND** the product makes no guarantee that captures exclude the window
