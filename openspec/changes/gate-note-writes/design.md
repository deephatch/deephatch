## Decision

An edit requires an atomic compare-and-swap operation. At commit, the service must compare the exact revision of the intended item with the expected revision and reject any mismatch without mutating it. Each successful change must advance the revision. Another read before dispatch cannot close the race window. Readback after commit can identify drift but cannot undo a lost update.

The [existing source review](../secure-note-roundtrip/design.md) records the revision tolerance in the pinned Vaultwarden 1.37.5 path. Treat that backend and unknown capabilities as unqualified. Further client-side freshness checks do not change this decision. Do not infer safety from a server version claim or renderer input.

## Scope

Bind a frozen policy to the serialized test owner. The default grants no writes. Only the trusted exact atomic synthetic fixture can dispatch an in-place edit. Both synthetic fixtures need a separate explicit create flag to dispatch a new item. No current server is qualified for creation here. A blocked edit cannot silently become a new item. Read-only restart review still works without any write capability.

The [earlier model](../secure-note-roundtrip/design.md) now opts its existing successful write tests into the ideal synthetic capability explicitly. The offline Rust editor supports only personal note body edits. Before changing the draft, the trusted driver freezes an independently approved synthetic pair and requests a fresh observation. The editor assigns a checked nonzero observation generation unique in this process, separate from the selection generation. The result must match the pending observation, session permit, selection generation and item. The editor calls `matched_pair::assess` for the personal body operation and requires the synthetic V1 match including exact revision, all writers, key rotation and related changes. Dispatch checks this private draft decision before preflight and before installing any pending marker.

The generation prevents accidental replay within one process. It cannot authenticate a build or prevent a driver from relabeling old evidence. The trusted driver must discard observations across restarts, never reuse selection generations for new contexts, and revoke on lock or changes to policy, account, target, selection or builds. A rejected edit cannot be retried automatically. After explicit conflict review, the new baseline requires fresh qualification and a new change. The journal stores no authorization, and resolving an interrupted attempt grants none.

The earlier stock Vaultwarden control is historical evidence only. No shipped pair is approved. A production adapter would need independent evidence of backend guarantees and binding to the authenticated endpoint, account, session and operation.

## Evidence and limits

Two distinct permits prepare edits against the same revision. Both requests leave their owners before the second writer commits. The atomic fixture advances the revision by one microsecond. The first writer receives a conflict and cannot resubmit, even after a late acknowledgement. The winning owner confirms the full view and separate detail. The fixture is a deterministic ordering of synthetic events, with no live service or concurrency guarantee for a real backend.
