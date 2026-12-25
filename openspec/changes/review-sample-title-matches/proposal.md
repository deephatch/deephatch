## Why

Issue #83 asks the sample to warn before adding an item whose title matches an existing item. A title alone cannot establish identity or justify overwriting data.

## What Changes

- Flag possible title matches for available rows without exposing source or existing item values.
- Exclude matches from bulk selection. Require a separate Keep both decision for each matching row the user selects.
- Recheck the selection against the active vault before publishing a single batch.

## Capabilities

### New Capabilities

- `review-sample-title-matches` covers read-only comparison and explicit add-only resolution.

## Impact

The synthetic import planner, native collection, desktop wrappers and sample preview change. No live imports, file access, persistence, dependencies or network calls are added.
