## ADDED Requirements

### Requirement: Classify synthetic Windows messages before native revocation

The replay SHALL dispatch a session lock only for the supplied current session and SHALL distinguish system suspend and every supported resume reason from display-only power changes.

#### Scenario: Current session locks or the system suspends or resumes

- **WHEN** a synthetic current-session lock, suspend or resume arrives during unlock or while access is active
- **THEN** the native owner rejects late publication or invalidates active access, including after a fresh unlock and repeated resume

#### Scenario: Unrelated message

- **WHEN** another session locks or an unlock, power setting change or unrelated message arrives
- **THEN** the replay leaves pending and active authority unchanged and cannot reopen a locked session
