## Context

The sample can add one to four eligible rows from a fixed source. A temporary item may already have the same title as an available row.

## Goals / Non-Goals

Warn users before adding a similar title and keep both records only by explicit choice. This feature never merges, overwrites or deduplicates. Real exports and cross-vault reconciliation remain out of scope.

## Decisions

The native preview compares eligible titles against the whole current collection across item kinds, independent of search or selection. Trim surrounding whitespace on both titles and compare the complete results ignoring ASCII letter case only. Preserve internal spaces, punctuation, accents, Unicode composition and non-ASCII case. Compare only with items already present before this batch.

The planner passes each eligible title to a native predicate. The preview returns a boolean per row, suppressing flags for unavailable rows. No matching titles, IDs, counts or fields cross the preview bridge. Pending state retains only the source, token, eligible types, ordinals and flags.

Bulk controls affect non-matches only. Keep both enables an individual matching row without selecting it. The confirmation carries a separate array of consent ordinals. Require an exact set with no duplicates, including an empty array when no selected row has a match. A matching request consumes the preview token even when consent validation fails.

While holding the serialized owner, re-read each selected item and compare its title against the current authorized snapshot. Reject changed flags in either direction. Use the existing capacity-checked atomic append with fresh IDs. Never replace a matching row. Collection changes, lock and superseding previews retain their existing invalidation rules.

## Risks / Trade-offs

The flag discloses that at least one title matches. False positives and false negatives are possible. The fixed sample uses distinct eligible source titles. This design does not resolve conflicts between arbitrary rows in a new batch.
