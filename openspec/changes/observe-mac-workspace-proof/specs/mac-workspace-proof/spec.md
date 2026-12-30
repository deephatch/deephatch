## ADDED Requirements

### Requirement: Collect bounded Mac power observations

The separate developer command SHALL require explicit opt-in and emit only fixed status text, classified power events, relative times and synthetic outcomes.

#### Scenario: Display sleep followed by suspend and repeated wake

- **WHEN** the observer receives those events in sequence
- **THEN** it checks continued authority on display sleep and cancellation, loss of session and index, and rejection of held work on each system event using separate synthetic fixtures

#### Scenario: Missing or unexpected delivery

- **WHEN** no event arrives before the deadline or an unexpected payload or channel loss occurs
- **THEN** the command exits unsuccessfully without recording private payloads
