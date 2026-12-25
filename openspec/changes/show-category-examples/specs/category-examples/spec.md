## ADDED Requirements

### Requirement: Fixed category illustrations

The sample guide SHALL offer three or four fixed fictional field pairs for each of the 22 published categories and Custom. Unknown SHALL have none. The examples SHALL contain neither source item data nor usable sensitive material.

#### Scenario: Inspecting a guide-only category

- **WHEN** a reader chooses SSH Key
- **THEN** the illustration describes a fictional use and shows an omission marker for the key
- **AND** neither creation nor transfer is offered through the illustration

#### Scenario: Unrecognized category

- **WHEN** a reader selects Unknown
- **THEN** the guide shows no example fields or reveal control and preserves the review guidance

### Requirement: Explicit presentation

The guide SHALL hide example values initially, provide an explicit reveal and hide action and retain existing session and preview boundaries.

#### Scenario: Changing category

- **WHEN** a reader reveals one illustration and chooses another category
- **THEN** prior values disappear and any new illustration starts hidden

#### Scenario: Ending a session

- **WHEN** the session locks while an illustration is visible or the guide is loading
- **THEN** dynamic content is cleared and stale responses cannot repopulate it
