# Editing in the sample session

The native session records IDs after successful local insertion. An imported note is a session copy. Titles and ID prefixes confer no authority. Removing the copy leaves its source marked as imported until lock, preserving the one-import-per-source rule. Built-in and live items stay read-only.

All four commands use the existing packaged-document, focus and generation guards and run under the serialized native owner. Beginning an edit requires the selected visible item, a current permit and native membership. It returns a typed draft with a fresh random revision. The owner retains only the revision, ID and snapshot selection for this operation. Opening another edit, searching, selecting, changing the collection or locking invalidates that revision.

Matching cancellations, saves and removals consume the revision before further validation. Save requires the same ID and type as the original, uses the same input validation as creation and returns the unchanged ID. Removal requires an explicit true boolean. Both operations replace the snapshot, rebuilding title search and invalidating previous selection handles and pending import confirmations. Failed validation leaves item contents intact.

The UI receives editable data only after a deliberate edit request. Lock discards session state and draft references. This does not guarantee memory erasure. The native window smoke requires a separate focused desktop run.
