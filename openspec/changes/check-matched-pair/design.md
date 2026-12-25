## First target

Plan for DeepHatch paired with one explicitly approved temporary Vaultwarden server fork build. The Jiff-based Bitwarden SDK fork is compiled into clients. Its revision and dependency checks cannot identify or qualify the server. Replacing either fork requires its own review.

Protocol v1 describes only a conditional body change on one active, unarchived personal Secure Note. A future implementation must bind the authenticated account, key context, item identity and exact full-precision revision. Compare and update the encrypted body, item revision and account revision atomically. Preserve the other fields. A successful response still needs the [read-back checks](../secure-note-roundtrip/design.md). This policy checks compatibility only. It cannot validate an individual note or submit a change.

## Inputs and trust

An independent review process would pin both artifact SHA-256 digests, server family and exact protocol together. The offline driver supplies one such expected pair and one observation. There is no production allowlist, live discovery, endpoint parameter or capability negotiation. A self-reported server version, a matching release number or the presence of an SDK feature is insufficient.

The driver owns a current nonzero generation scoped to the session, account, deployment, reviewed policy and artifact pair. Invalidate observations before any change to that context, including lock, expiry, upgrades and rollbacks. Allocate a fresh generation without reuse, discard cached evidence across restart and stop on exhaustion. Compare against the current generation again after asynchronous work. The function cannot authenticate inputs, observe time or detect reuse by a caller.

## Consistency requirements

Each property needs independent evidence for the exact pairing. Missing evidence stays false.

- A stale body revision leaves the item and account unchanged.
- Every writer, including ordinary full edits and background operations, honors the condition or refuses before side effects. A test-only marker or a single conditional route is insufficient.
- Account key rotation cannot strand data under different keys. Reject before re-encrypting anything or recover the complete account consistently.
- Related rows and files stay consistent across sharing, batch trash, restore, purge, folder and collection changes, and attachment operations. Reject unsupported operations before cleanup or demonstrate complete recovery, including storage outside the database.

These safeguards are prerequisites even though the v1 operation excludes rotation and related changes. A synthetic match grants no session, read, write or release authority. The current proof does not qualify a deployed pair.

## Upgrade and retirement

Use separate protocol and application release numbers. During an upgrade, suspend edits, drain pending work and reconcile ambiguous outcomes. Verify backups and schema compatibility, invalidate the prior generation, install reviewed builds and collect fresh evidence. An unsupported or uncertain result stays blocked. Do not retry through a legacy full save, create a copy automatically, change protocols or switch providers.

V2 is reserved and always blocked. A future migration could temporarily support v1 and v2 side by side only after separate qualification of each exact pair and mixed writers. Require explicit protocol selection, a bounded overlap and a retirement deadline. Remove old approvals when the window closes. For rollback, verify the prior pair is still approved for the current data and schema, restore consistent state if necessary and reassess with fresh evidence. Never reuse the previous decision.

Retire the temporary server fork only after separate upstream Vaultwarden and Bitwarden qualification, migration rehearsal and rollback checks. Neither target inherits fork evidence. No other server family is accepted by this model.
