## ADDED Requirements

### Requirement: Bind a synthetic SDK edit to one editor dispatch

The offline SDK probe SHALL use the qualified native editor and check both the selected detail and the entire supported inventory before dispatch and after acknowledgement.

#### Scenario: Body change and fresh read

- **WHEN** a qualified user changes one fictional note and the returned inventory order changes
- **THEN** only the selected encrypted body and its revision may change
- **AND** the complete decrypted view and the unchanged same-title neighbor must match before the editor confirms

#### Scenario: Preflight fails

- **WHEN** qualification is absent, the session locks or either preflight observation is inconsistent
- **THEN** no proposal or pending attempt is produced

#### Scenario: Only the revision changed

- **WHEN** the selected note has a new revision but all other fields are unchanged before dispatch
- **THEN** the draft remains available for conflict review without creating an attempt

#### Scenario: Uncertain readback

- **WHEN** a read fails, the session locks or any unrelated field, ciphertext or record changes after acknowledgement
- **THEN** the editor drops the draft and the pending case remains unresolved
