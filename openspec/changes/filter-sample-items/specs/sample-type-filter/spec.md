## ADDED Requirements

### Requirement: Accessible offline type filter

The offline sample SHALL provide a keyboard-accessible **Filter by type** selector defaulting to **All types** with 22 fixed item types. It SHALL narrow existing native title-search summaries by kind without reading item details, expanding IPC or showing a filter in the local Vaultwarden client.

#### Scenario: Combine type and title

- **WHEN** the user selects a type with a title query already present
- **THEN** the query remains and only matching summaries of that type appear in native result order

#### Scenario: Keyboard navigation and empty results

- **WHEN** the user changes the type with the keyboard
- **THEN** the selector retains focus and Tab reaches the first result when available
- **AND** an accessible status distinguishes an empty category from a combined search with no matches

#### Scenario: Local Vaultwarden client

- **WHEN** the user opens the local Vaultwarden client
- **THEN** only the existing title search is offered for narrowing results

### Requirement: Safe filter transitions

Changing type SHALL clear selection, revealed data and pending work through the existing search path. The filter SHALL be local to the current unlocked sample session.

#### Scenario: A detail request completes late

- **WHEN** the user changes type while a previous item request is pending
- **THEN** the late response cannot restore its selection or details

#### Scenario: Keep the choice

- **WHEN** the user changes the title query, cancels an action or retries a failed search
- **THEN** the selected type stays active

#### Scenario: Return to all items

- **WHEN** the sample locks, Quick Access opens or creation, editing or import succeeds
- **THEN** the type choice returns to **All types** and no previously revealed value remains visible
