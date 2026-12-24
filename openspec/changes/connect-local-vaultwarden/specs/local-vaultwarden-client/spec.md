## ADDED Requirements

### Requirement: Local synthetic sign-in

The development client SHALL start locked and authenticate only against the isolated multi-item fixture over verified loopback TLS. It SHALL keep passwords and session tokens out of persistent application storage and diagnostics.

#### Scenario: The local service is unavailable or rejects credentials

- **WHEN** authentication, transport validation or decryption fails
- **THEN** the client remains locked with no items visible and offers a safe retry

#### Scenario: The developer supplies the synthetic password

- **WHEN** a current attempt authenticates and validates the encrypted collection
- **THEN** the developer can search titles and select either identically named note by server identity
- **AND** the selected body appears only after explicit reveal

### Requirement: Revocation takes precedence

The native client SHALL revoke browsing and pending authorization on explicit lock and window focus loss. The renderer SHALL clear the query, password and visible vault contents and ignore stale replies.

#### Scenario: Lock during authentication

- **WHEN** the window loses focus before an unlock result returns
- **THEN** a late success cannot publish a session or populate the view

#### Scenario: Lock while reading

- **WHEN** the developer presses Escape after revealing a note
- **THEN** the note disappears and the previous session can no longer retrieve it
