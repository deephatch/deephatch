## Decisions

Use the existing edit path for `demo_copy_note`. Require exactly session, id, revision, title and note. Check active session, current selection and editable membership before consuming the matching one-use revision. Validate the revision's immutable collection selection again and require a Secure Note with the original ID. Neither a matching identifier prefix nor a client-provided kind grants access.

Reject a proposed title equal to the original after trimming surrounding whitespace and ignoring ASCII letter case. Internal spacing and non-ASCII case remain significant. This compares the source and proposed titles only. Other records may have duplicate titles.

The serialized owner uses the existing insertion path and its limits of 128 UTF-8 bytes for title, 8192 for body and 25 total items. It returns only the fresh ID. A successful insertion invalidates selection, pending revisions and import preview tokens while keeping previously added source rows consumed. Refresh the list and select the new item with details hidden.

## Limits

Only fictional temporary data participates. Lock discards both notes. No durable copy, server reconciliation or independent SDK storage probe participates in this operation.
