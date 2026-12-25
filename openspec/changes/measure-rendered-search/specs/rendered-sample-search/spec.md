## ADDED Requirements

### Requirement: Measure the visible search result path separately

The dedicated synthetic search smoke SHALL retain the original IPC measurements and report separate warm p95 observations for the rendered result list with 10,000 indexed titles.

#### Scenario: Measure an updated result list

- **WHEN** the focused WebView receives a title query yielding ten, one or zero hits
- **THEN** the smoke times input dispatch through the first ready frame and layout of the first result or empty message
- **AND** each query reports nearest-rank p95 from 200 samples after 20 warmups

#### Scenario: Verify keyboard focus

- **WHEN** results are ready
- **THEN** focus remains in search and Down moves to the expected first hit if present
- **AND** Up from the first hit returns focus to search while Down on an empty list keeps search focused

### Requirement: Fail closed on invalid evidence

The smoke SHALL accept only six bounded integer timings and verify the locked state before passing.

#### Scenario: Invalid report or active session

- **WHEN** a report is malformed or the native owner still holds a session or permit
- **THEN** the smoke fails without logging arbitrary WebView text

#### Scenario: Finish a valid run

- **WHEN** all measured cases and navigation checks complete
- **THEN** Escape clears the results and the native owner releases the permit and session

#### Scenario: Interrupted rendered query

- **WHEN** an input loses focus or its session, receives a rejected search or wrong result count, or misses the four-second budget from dispatch through layout
- **THEN** the smoke fails with a fixed diagnostic and does not retry or report a partial timing series
