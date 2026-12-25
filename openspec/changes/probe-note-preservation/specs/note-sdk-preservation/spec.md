## ADDED Requirements

### Requirement: Keep supported synthetic note fields

The opt-in SDK test SHALL serialize encrypted Secure Notes before and after a body-only edit and compare both complete decrypted views without logging the contents.

#### Scenario: Supported personal example

- **WHEN** the SDK reopens the edited synthetic example
- **THEN** the Unicode body matches the edit and all unrelated fields, including the per-item key and custom fields, remain unchanged

### Requirement: Reject incompatible input

The probe SHALL refuse a rewrite if an unknown property or subtype may be lost, a field cannot be read, or the original cannot be confirmed.

#### Scenario: Extra nested property

- **WHEN** the synthetic Secure Note contains an extension or an unsupported subtype
- **THEN** the probe rejects the original representation before SDK normalization

#### Scenario: Unreadable custom field

- **WHEN** a hidden field belongs to a different encrypted item
- **THEN** the probe returns no rewritten envelope even if other fields remain readable
