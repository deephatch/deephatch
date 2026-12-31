## Draft and journal

The serialized owner supplies a current selection and a new observation on each dispatch. Only a live permit with the original selection generation and ID may proceed. A valid observation must describe a personal Secure Note with the exact original body and opaque revision. Compare text and revision without normalization.

A valid different revision enters the existing conflict phase without opening a pending attempt, even if the observed text matches the draft. Review requires the same unlocked selection, explicit reconciliation with a new revision and another deliberate edit. A wrong item, unsupported type, invalid observation or different body at the same revision revokes the draft. A retry with the old snapshot alone cannot send. A duplicate dispatch while waiting for acknowledgement or verification cannot start another attempt or clear the existing block.

## Trusted driver obligations

The editor cannot prove that a snapshot is fresh. The trusted driver must independently refresh the selected detail and full inventory before dispatch, confirm their agreement and compare against the authorized baseline. Require the expected account, item ID, supported shape, stable set of IDs, unchanged neighbors and all untouched fields. Preserve neighbors by ID even with identical titles. Refuse missing, duplicate, changed or unsupported records and handle any changed selection or lost trust by revoking the draft. Never substitute a cached observation on read failure.

After acknowledgement, fetch independent detail and inventory again and verify the expected change and unchanged neighbors before confirming the editor's readback. On uncertainty retain the pending block. Revoke on lock and do not carry completion handles into another session.

This comparison cannot close a race between read and write. Server-side conditional updates and separate recovery evidence remain necessary. No CLI integration or new write authorization is introduced.
