## Context

The earlier in-memory model ends an interrupted operation in manual review. This exercise starts a new read-only review in another process. Only a previously recorded acknowledgement permits verification.

## Decisions

Use the Python spawn context on each platform. Every scenario has a separate temporary directory with one fixed fixture attempt. The writer records a pending marker before dispatch. The simulated service appends a fixed acceptance marker, making extra requests observable. Flush and sync the markers before abrupt process exit. The acknowledged path records the operation, ID and revision recipe only after the owner validates the reply.

The harness supplies a trusted fixed fixture scope and operation, independently of journal contents. Require the exact expected journal bytes within a bounded read. The markers select deterministic synthetic rows in memory. They never contain note text or permits. A missing acknowledgement remains unresolved even when the server marker indicates success.

A fresh owner reconstructs and validates the expected change using the original model. Only an opaque read attempt and acknowledged ID leave the owner. The driver reads the simulated server marker independently for full sync and detail. The original reconciliation checks bind both to this attempt and session and compare the expected record and all neighbors, including opaque JSON. A revoked session cannot resume. Every recovery attempts to dispatch again and checks zero sends and one original acceptance.

## Limits

The driver models authenticated reads, account scope and freshness. The fixed marker recipes provide no production journal integrity, rollback detection or power-loss guarantee. The tests cover process death only. SDK preservation, server concurrency, official-client readback and real restart safety remain separate gates.
