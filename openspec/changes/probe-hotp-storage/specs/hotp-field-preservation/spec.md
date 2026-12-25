## ADDED Requirements

### Requirement: Preserve a synthetic opaque HOTP marker across a Login edit

The opt-in SDK probe SHALL require exact equality of a synthetic HOTP marker stored in `Login.totp` after field-level SDK encryption, JSON serialization and decryption, before and after a username-only edit. The probe SHALL use an unusable secret placeholder and SHALL NOT print field values, generate codes, parse or advance counters, contact a service or perform an import.

#### Scenario: Username change retains opaque text

- **WHEN** the fixture counter contains leading zeros and a value beyond JavaScript’s safe integer range
- **THEN** the initial and edited Login views and independently decrypted fields match the original marker exactly and the edited username survives

#### Scenario: Different text still decrypts

- **WHEN** a validly encrypted fixture omits leading zeros or rounds the counter digits
- **THEN** the preservation check fails

#### Scenario: Field is lost or cannot be decrypted

- **WHEN** the marker is missing, null, malformed or encrypted under a different key
- **THEN** the preservation check fails even if the SDK returns a partial Login view
