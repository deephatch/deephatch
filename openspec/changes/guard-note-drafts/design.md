## Ownership

Keep one editor on the serialized native owner across locks. A trusted driver authorizes callers and supplies a live SessionPermit plus a nonzero generation unique to the current selection, account, key and pair context. It must call revoke immediately on lock, selection or context changes. Matching also checks permit cancellation and allocation identity on use. Revocation drops the draft and original. This makes no memory zeroization claim.

The driver verifies the personal Secure Note classification and freshness. IDs and opaque exact revisions share the existing 1–128 byte token validator. Never parse a revision as a time or normalize it. Bound each synthetic body to 4096 UTF-8 bytes, excluding blank or NUL-containing bodies. Keep bytes unchanged. Drafts, snapshots and requests have no debug formatter or logging path.

## Save decisions

1. Begin from a current snapshot and explicitly change the body. Invalid or unchanged input clears a previous change. Dispatch marks the attempt pending before lending the request to its synchronous native caller. The caller must never replay or copy it for retry.
2. An explicit conflict leaves the proposed text available for comparison while unlocked. To continue, the user accepts a fresh baseline with another revision and makes a new change. Discarding the draft also discards the proposed text.
3. Only a distinct valid acknowledgement revision can start readback. The trusted driver obtains a fresh observation for this handle after acknowledgement. Compare identity, kind, revision and body exactly. A match alone before acknowledgement cannot confirm a save.
4. Unknown completion, unusable acknowledgement or mismatching readback drops the draft and keeps an opaque pending marker. Revoke on interruption, including failed readback. Lock cannot clear the marker. A late callback cannot repopulate state. An unlocked trusted operator must independently establish terminal no-commit or reconcile a confirmed commit for that case. The matching case handle clears only the block. Absence, elapsed time and matching content are insufficient. This model cannot establish terminal evidence itself.

This process-local model cannot cover restart. A real implementation would need durable attempt tracking before dispatch and the separate [recovery protocol](../secure-note-roundtrip/design.md). Recreating the editor on unlock would defeat the block. No network adapter or write authorization follows from this model or the [pair assessment](../check-matched-pair/design.md).

## Separate Mac exercise

Limit the private two-way exercise to one disposable synthetic note and three fixed lantern-color texts. The SDK reads a verified local SQLite snapshot to avoid changing signed-in device state. Exact-revision writes use restricted HTTPS only. No arbitrary text, real vaults, conventional full-item fallback or production authority. This design records scope only. Offline tests cannot demonstrate the private exercise or establish pair compatibility.
