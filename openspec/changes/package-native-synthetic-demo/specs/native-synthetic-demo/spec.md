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

### Requirement: Accessible local preview interactions

The shared renderer in local preview mode SHALL expose keyboard focus, control names, instructions and state through the accessibility tree. It SHALL keep revealed note contents outside live regions and remove those contents on hide or lock.

#### Scenario: A keyboard user unlocks and retries a failed search

- **WHEN** the user submits the sample password
- **THEN** the focused lock button describes the pending sync, and successful unlock moves focus to search with keyboard instructions
- **AND** a failed search exposes a polite status and a keyboard-accessible retry action

#### Scenario: A keyboard user distinguishes equal titles and locks

- **WHEN** the user navigates equal titles, selects a result and reveals its note
- **THEN** the result exposes its title, kind, identifier and pressed state, and the reveal control exposes its expanded state
- **AND** a timeout while the window is active restores focus to the password field with the lock reason and removes all result and detail content from the accessibility tree

### Requirement: Keep private packaging diagnostics bounded

The developer wrapper SHALL omit supplied paths, raw errors and signing tool output from its CLI diagnostics while retaining signature verification.

#### Scenario: Signing or verification fails

- **WHEN** ad hoc signing or subsequent verification fails
- **THEN** the wrapper removes the new bundle and reports fixed failure guidance without disclosing paths

#### Scenario: Inspect one candidate before review

- **WHEN** the operator separately checks an executable for the current local home path
- **THEN** the read-only check distinguishes a literal match, absence and unavailable evidence without printing that path
