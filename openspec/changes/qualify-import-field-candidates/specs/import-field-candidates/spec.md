## ADDED Requirements

### Requirement: Project only compatible candidate fields

The offline planner SHALL expose fixed proposed destination kinds and field paths without retaining source values in the report.

#### Scenario: A form hint conflicts with the designation

- **WHEN** a field designates a username but marks the value as a password
- **THEN** the preview withholds the username and counts a login review finding

#### Scenario: Both form hint spellings are present

- **WHEN** a synthetic login field supplies both type spellings, repeated metadata or incompatible metadata
- **THEN** the preview withholds the candidate even when the displayed row limit has been exceeded

### Requirement: Keep concealed section values out of visible destinations

The planner SHALL leave concealed section fields unmapped and report a fixed follow-up action.

#### Scenario: A section contains a concealed field and a label

- **WHEN** the planner scans a section with a hidden value and title
- **THEN** it flags both concealed data and section metadata without including their values
- **AND** the item contributes only once to the distinct review count

#### Scenario: A synthetic key marker is empty

- **WHEN** the only key marker contains null, blank text or an empty object
- **THEN** the planner prompts the user to check for missing private material
