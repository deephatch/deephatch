## ADDED Requirements

### Requirement: One offline sample Login

The ordinary and import-enabled offline samples SHALL each contain exactly one synthetic Login, searchable only by title. The local Vaultwarden fixture SHALL remain unchanged.

#### Scenario: Title search

- **WHEN** the user searches for the Login title
- **THEN** the result contains only the synthetic ID, title and sample-specific kind

#### Scenario: Local client

- **WHEN** the local client loads its five-item fixture
- **THEN** it has no synthetic Login row and unsupported Login items cannot act as the offline example

### Requirement: Explicit display of fictional credentials

The offline sample SHALL display a constant mask before explicit reveal and expose the website, username and password solely as inert text through the selection-bound detail action.

#### Scenario: Inspecting a login

- **WHEN** the user selects the Login and activates Reveal login and password
- **THEN** all three fields become visible without opening a website, authenticating or writing to the clipboard

#### Scenario: Clearing details

- **WHEN** the user hides, searches, changes selection or locks
- **THEN** all three values are removed from the renderer and late replies cannot restore them
