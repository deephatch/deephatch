## ADDED Requirements

### Requirement: Evidence-based coverage

The preview SHALL distinguish display, creation, preservation, destination requirements and review actions for 22 published categories plus custom and unknown templates. Only evidenced IDs SHALL classify source items.

#### Scenario: An unsupported or unverified category appears

- **WHEN** a source category lacks a verified field mapping
- **THEN** the report includes a fixed category and an unsupported finding without offering a substitute item type
- **AND** unmatched identifiers count as unknown without revealing source data

#### Scenario: A known inventory type has a sample editor

- **WHEN** a card or identity is recognized
- **THEN** its session-only creation capability remains distinct from import eligibility

### Requirement: Separate discovery from usable access

The preview SHALL provide fixed review actions for OTPs, passkeys, attachments, recovery codes, SSH keys and history. It SHALL never expose credential values or claim successful authentication.

#### Scenario: Repeated or ambiguous sensitive fields

- **WHEN** the same warning marker occurs repeatedly in a section field with mixed values
- **THEN** the report counts that risk once for the field and preserves the ambiguity finding

#### Scenario: Passkeys absent or marked

- **WHEN** a desktop archive contains no recognized marker or only a passkey marker
- **THEN** the report distinguishes unknown coverage from marker detection and neither authorizes sign-in
- **AND** the guide advises supported mobile Credential Exchange or re-enrollment and verification before retiring source access
