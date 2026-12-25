## ADDED Requirements

### Requirement: Offline comparison of synthetic Login passkey fields

The opt-in probe SHALL compare all synthetic `fido2Credentials` fields, optional presence and list order after SDK field-level encryption, serialization and decryption and after an unrelated Login edit. The probe SHALL use no actual passkey material and emit no field values.

#### Scenario: Username edit

- **WHEN** an unrelated username changes and the Login passes through the pinned SDK again
- **THEN** both credential entries retain every original field and the same order

#### Scenario: Incomplete or invalid result

- **WHEN** a synthetic entry is removed, reordered, loses an optional value or fails to decrypt
- **THEN** the preservation check fails even if the SDK returns a partial Login view
