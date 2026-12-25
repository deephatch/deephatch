## ADDED Requirements

### Requirement: Value-free credential warnings for embedded examples

The sample preview SHALL report fixed omission codes derived from recognized markers in the embedded examples, retain existing review reasons and show the corresponding next steps without displaying any marker or credential values.

#### Scenario: Counter-based code and passkey

- **WHEN** the 1Password example is previewed
- **THEN** Login row 2 retains credentials and history, adds HOTP and passkey warnings and advises keeping the original authenticator without advancing its counter and testing a replacement passkey

#### Scenario: Time-based code and passkey

- **WHEN** the Bitwarden example is previewed
- **THEN** Login row 1 retains credentials, adds TOTP and passkey warnings and advises verifying replacement code setup and a replacement passkey before removing existing access

### Requirement: Warnings never authorize credential handoff

The sample SHALL preserve seven preview rows and four eligible rows per source and reject any selection containing a reviewed Login before the provider supplies values.

#### Scenario: Mixed selection

- **WHEN** a confirmation includes both the blocked Login and eligible Login row 7
- **THEN** no item values are requested and the vault remains unchanged

#### Scenario: Clean Login

- **WHEN** eligible Login row 7 is added
- **THEN** no OTP setup or passkey is included and the preview retains its general transfer warning
