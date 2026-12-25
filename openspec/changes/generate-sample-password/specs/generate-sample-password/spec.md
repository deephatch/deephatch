## ADDED Requirements

### Requirement: Bounded offline suggestions

The offline Login editor SHALL offer an OS-random password or passphrase only in an unlocked, focused sample session. The native command SHALL be absent from the live and read-only hosts.

#### Scenario: Random password

- **WHEN** a user requests a password of 16 to 64 characters with a default length of 24
- **THEN** each valid string has equal sampling weight and contains uppercase and lowercase ASCII letters plus each enabled optional group
- **AND** disabled groups are absent

#### Scenario: Passphrase

- **WHEN** a user chooses 10 to 12 words
- **THEN** each word is independently selected with equal weight from 256 distinct words and joined with hyphens within the editor limit

#### Scenario: Invalid settings or unavailable randomness

- **WHEN** settings are malformed, the random source fails or the retry budget expires
- **THEN** generation fails without a partial suggestion, fallback or change to the draft

### Requirement: Explicit replacement

The editor SHALL support keyboard access and keep suggestions masked and out of diagnostics, search, persistent storage and clipboard.

#### Scenario: Applying a suggestion

- **WHEN** the user explicitly chooses Use
- **THEN** the masked draft password is replaced and the item still requires a separate save

#### Scenario: Abandoning a suggestion

- **WHEN** a suggestion is discarded, the editor closes or the vault locks
- **THEN** the pending value is cleared and late replies cannot restore it
