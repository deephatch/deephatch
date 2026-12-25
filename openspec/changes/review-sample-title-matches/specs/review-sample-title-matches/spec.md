## ADDED Requirements

### Requirement: Value-free title warning

The offline sample SHALL flag available rows matching an existing whole title after trimming surrounding whitespace and ignoring ASCII case across all item kinds.

#### Scenario: A different item kind has the same title

- **WHEN** an eligible card title matches a note outside the current search results
- **THEN** the preview shows a warning without returning either title, item fields or existing IDs
- **AND** consumed and omitted rows remain unavailable

### Requirement: Individual authorization to keep both

The sample SHALL exclude matches from bulk selection, require exact separate consent for selected matches, and preserve every existing record.

#### Scenario: Add a separate copy

- **WHEN** the user checks Keep both and selects a matching row individually
- **THEN** confirmation can add that row with a fresh ID and the original is unchanged

#### Scenario: Invalid or stale consent

- **WHEN** consent is missing, repeated, extra, malformed or inconsistent with the current match state
- **THEN** the entire batch is rejected and the matched preview token cannot be reused
