## Context

Each built-in source offers one note, card, identity and Login. Existing omitted rows and rows already added in this session must remain unavailable. The six fixtures and temporary records share a 25-item limit.

## Goals / Non-Goals

Allow any nonempty subset from one source. Keep the migration guide read-only and the preview value-free. Mixed-source batches, persistent transactions and real exports are out of scope.

## Decisions

The existing confirmation command accepts the active session, source, latest preview token and an array of ordinals. After matching the session, source and token, consume that token even on validation failure. Inspect the borrowed array before allocating a selection. Remove each ordinal from the preview’s available set to reject duplicates, omitted rows and previously consumed entries before resolving any item.

Build all selected records with fresh IDs and the existing native field validators. Validate capacity, uniqueness and collection integrity together in a replacement snapshot. Publish once under the current permit and owner mutex. Only after publication mark the new IDs editable and the corresponding source rows consumed, then revoke prior selections and edit revisions. A failed batch leaves the collection, revisions and prior import history intact. A fresh preview is required to retry.

Return only the new IDs in request order. The UI submits in preview order and opens the first selected copy with details hidden. Lock clears temporary rows, history and pending previews.

## Risks / Trade-offs

This operation is atomic only within the current in-memory session. A lost response can occur after publication. Reopening the preview shows the native per-row status. Removing a copy does not restore eligibility before lock.
