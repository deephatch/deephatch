# Synthetic Secure Note qualification

## Scope and trust

`tests/test_secure_note_roundtrip.py` uses synthetic JSON in memory. It has no transport, SDK, file storage or credential input. A permit represents one authenticated endpoint, account and unlock generation. A separate object identifies each request. The owner serializes actions and admits exactly one intent. The test driver supplies modeled trustworthy decisions about completeness, authentication, personal ownership and write permission. These decisions still need implementation and independent verification in the real client.

The model accepts at most eight personal Secure Notes per complete view. It caps each serialized record at 8 KiB, the title at 256 UTF-8 bytes and the body at 4096 UTF-8 bytes. These conservative test bounds do not describe Vaultwarden limits. The synthetic data projection omits server-managed metadata and uses a six-fractional-digit UTC timestamp. A future adapter must separately validate the complete wire schema, known metadata, encrypted limits and exact server timestamp format before projecting.

## Pinned server behavior

The reference is Vaultwarden 1.37.5, pinned by digest in `dev/vaultwarden/compose.json`.

- [Personal create](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L383-L409) takes `POST /api/ciphers`, checks `encryptedFor` against the caller, clears the prior revision and creates a new cipher. A lost response offers no safe basis to repeat this POST.
- [Edit](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L723-L754) takes `PUT /api/ciphers/{id}`, checks access and organization, and calls the shared update path. [Revision handling](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L454-L467) checks an optional `lastKnownRevisionDate`. A parse failure logs a warning. For a valid date the stale guard triggers only when the difference in whole seconds exceeds one. Even a successful update can miss a nearby concurrent write.
- [Record handling](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L542-L585) selects `secureNote` for type 2, removes certain `response` members, replaces multiple fields, and saves before other metadata operations. [Request fields](https://github.com/dani-garcia/vaultwarden/blob/6ed6921cc2b0e03b4d74189574d2a5e71c512e97/src/api/core/ciphers.rs#L258-L320) define a finite projection. Never assume arbitrary unknown top-level fields survive.

## Decisions

The trusted test driver supplies the initial view and acquires a fresh complete view immediately before dispatch. The model cannot establish network freshness. Both views must be unscoped full snapshots with no requested item ID or prior attempt. Reject detail reads and previous reconciliation results at either step.

Require an exact fresh baseline before dispatch, including the selected ID, revision and full supported content. Edit only the note body. Preserve nested opaque JSON members of the synthetic Secure Note object through a type-sensitive canonical comparison. Decline unsupported shapes, normalization-sensitive keys, duplicate keys and unfamiliar top-level data. Keep actual unsupported records read-only until their complete roundtrip is qualified.

An acknowledgement supplies a candidate ID and revision. A create needs a new ID. An edit needs the same ID and an advancing revision. Require both a complete fresh view and an independently requested detail for the acknowledged ID bound to the same permit and attempt. Compare every expected record, including unchanged neighbors. A lost acknowledgement leaves the result unresolved even if a matching title or body appears later.

Interruption before dispatch cancels the change. After dispatch it requires manual review. A stale response requires conflict resolution. Ignore late completions after revocation. Never automatically retry. A new model owner represents a separately authorized action. The model cannot prove durability across process restarts, erase copies held outside the owner, or exclude a racing change overwritten between preflight and save.

## Live gate after read-only acceptance

Use a newly authorized disposable account isolated from the standing fixtures. Verify the pinned SDK encrypts and decrypts the complete supported record. Compare full sync, independent detail and official-client observations after creation and editing. Check duplicate titles, Unicode, unknown extensions, unchanged neighbors, ownership, permissions and deletion. Race another client inside and outside the server revision tolerance. Inject connection loss before and after persistence, restart, lock and repeat sync. Require evidence of reconciliation without a second write. Keep writes disabled while overwrite prevention, extension preservation or restart recovery is unresolved.
