## Trusted driver

The driver owns a stable absolute location under an existing private directory on a local Unix filesystem that supports exclusive file locks and directory sync. It knows independently whether this is first use. Call initialize once to create a new directory. Thereafter call reopen only. Stop on error, including a missing directory. Never initialize again, change locations or use the memory-only default as recovery. The owner must still revoke on lock and context changes.

Use a 0700 directory and a 0600 regular single-link file named state. Hold an exclusive file lock for the lifetime of the editor. Sync the initial file, directory and parent. Recheck permission bits, directory and file ownership agreement, file identity, length and expected byte before each transition. In-place replacement of the one byte keeps the lock on the same inode. A failed transition revokes the draft and prevents further transitions on that instance.

## Ordering and evidence

- The initial byte is I. Before lending the first dispatch, set the in-memory block, change I to P, sync the file, recheck the byte and check the session again. Interruption before returning the request can conservatively block a save that never left the process.
- Keep P across lock, acknowledgement, unknown outcomes and failed readback. Reopening P creates a fresh opaque pending case. It does not recover a request. No ID, revision, body, digest or session data goes to disk.
- Only definitive conflict, verified readback or explicit case resolution can transition P to I. The in-memory attempt or case must match first. Clearing follows terminal evidence, so interruption during clearing can leave a conservative block or a completed transition. A stale callback cannot clear a newer attempt.
- An operator must have independent authoritative evidence for the exact outstanding operation to resolve a case. If that evidence cannot be established, stay blocked. The marker itself provides none. Never infer resolution from absence or matching text.

## Limits

This checks normal process exit without destructors and subsequent reopen. It assumes trusted paths and a cooperative driver. It provides no protection against replacement by a hostile local writer, rollback to an old valid byte, filesystem or hardware failure, or loss of the driver's initialization knowledge. It makes no power-loss or Windows durability claim. The existing synthetic model still controls freshness, conflict handling and readback. Its 4096-byte UTF-8 limit now rejects Unicode controls other than LF and horizontal tab.
