## ADDED Requirements

### Requirement: Explicit HOTP review

The offline planner SHALL report explicit HOTP types only within recognized OTP strings, without exposing values, generating codes or reading or changing a counter.

#### Scenario: Duplicate and mixed evidence

- **WHEN** one section field contains several OTP values including a HOTP URI type
- **THEN** the planner counts one HOTP finding and one generic OTP finding for the field
- **AND** any ambiguity warning remains present

#### Scenario: Misleading labels or parameters

- **WHEN** evidence consists only of a label, counter parameter or URI outside a recognized OTP string
- **THEN** no HOTP finding is inferred and existing review decisions remain in place

#### Scenario: Planning a transfer

- **WHEN** the user reviews an explicit counter-based indicator
- **THEN** the guidance states that HOTP is unsupported, calls for authoritative counter preservation and safe synchronization before switching, and offers re-enrollment
