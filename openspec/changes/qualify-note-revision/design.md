## Decision

Exercise the storage assumption behind [the dispatch policy](../gate-note-writes/design.md) in a temporary SQLite database. Each writer closes its preflight read before a barrier releases both. Either can win. An immediate transaction serializes the writers. The update itself requires one exact ID, owner, personal scope, active Secure Note kind and subtype, and expected revision. A zero-row result rolls back without creating anything. The caller supplies a trusted owner in this model. Authentication and authorization are outside the proof.

Use positive integer microseconds throughout. Reject coercible non-integers and exhausted revisions. A successful edit stores the later of the synthetic clock and the prior revision plus one microsecond. A regressing or repeated clock therefore cannot reuse a token. Finer database timestamps and less precise wire timestamps require an independently verified lossless mapping or a dedicated revision token. A lossy conversion cannot establish equality.

Only the opaque body marker and revision change on the item. A synthetic owner counter represents a second transactional effect. Return success only after commit. Inject a failure during the counter update and another at deferred constraint checking. Reopen a separate connection to compare the entire state, including metadata and neighbors. Fixed binary markers contain no note plaintext and exercise no encryption. These tests do not model retries, transport, lost acknowledgements, crash recovery or concurrent server processes.

## Pinned source boundaries

Read-only inspection of Vaultwarden 1.37.5 at commit `6ed6921cc2b0e03b4d74189574d2a5e71c512e97` shows the following boundaries.

- The [edit handler](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L723-L754) reads the cipher, checks access and organization and calls the shared updater.
- The [revision guard](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L454-L468) accepts an absent date, warns on parse failure and rejects a parsed stale date only when the whole-second difference exceeds one. The [record update](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L542-L585) saves the cipher before several metadata operations.
- The [persistence routine](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/db/models/cipher.rs#L438-L462) updates user revisions, takes the current time and upserts by identifier without an expected-revision predicate. Making the earlier comparison exact alone would still leave a gap before persistence.

The standalone test contains no upstream implementation and establishes no server capability. Qualification would require endpoint-specific evidence for exact storage comparisons, token advancement and serialization across every competing write path, scope validation, side effects, rollback, readback and recovery. Keep the existing dispatch gate closed.
