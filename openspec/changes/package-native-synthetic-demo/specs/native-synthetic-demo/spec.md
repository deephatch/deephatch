## ADDED Requirements

### Requirement: Packaged synthetic vault interaction

The opt-in native demo SHALL start locked and SHALL expose one credential-free action that unlocks the checked-in synthetic dataset. The renderer SHALL route browse and title search through the native session owner and identify duplicate-title selections by stable item ID.

#### Scenario: A keyboard user selects and reveals a Secure Note

- **WHEN** the user unlocks the sample, searches by title, and selects a result with the keyboard
- **THEN** focus and selection identify the chosen item, and its note body appears only after explicit reveal
- **AND** hiding the note removes its body from the rendered view

#### Scenario: A card or identity is selected

- **WHEN** the user selects a card or identity
- **THEN** the view identifies it and indicates that type-specific detail is unavailable

### Requirement: Renderer revocation

The native owner SHALL revoke the demo session on lock and focus loss. The renderer SHALL remove displayed and retained item content on explicit lock, Escape, loss of visibility, focus loss, native revocation, or a detected timing discontinuity. It SHALL discard results after their session or request ceases to be current.

#### Scenario: An asynchronous result arrives after lock

- **WHEN** a search, detail, or unlock reply arrives after the renderer has locked
- **THEN** the renderer remains locked and publishes no item content from the reply
- **AND** the unlock action is the next focus target when the window is active
