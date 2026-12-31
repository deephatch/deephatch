## ADDED Requirements

### Requirement: Check a fresh observation before dispatch

The editor SHALL require a new personal Secure Note snapshot for every dispatch and compare the selected ID, revision and original body before marking any attempt pending.

#### Scenario: The revision changed before dispatch

- **WHEN** a valid snapshot of the same note has a different revision
- **THEN** no request is returned and the journal remains idle
- **AND** the proposed text is retained only for review under the same live selection until explicit reconciliation and another explicit edit

#### Scenario: The observation is inconsistent or unsupported

- **WHEN** identity, classification or input validation fails, or the observed body differs at the same revision
- **THEN** the editor drops the dispatchable draft without opening an attempt
- **AND** supplying the old observation again cannot send a request

#### Scenario: The baseline matches

- **WHEN** the current selection and fresh observation match a valid draft's original snapshot
- **THEN** the editor may issue one request after the pending transition and preserves existing acknowledgement and verification requirements
