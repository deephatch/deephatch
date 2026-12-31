## Native rehearsal

Use [the synthetic regression](../../../crates/import-preview/tests/stage.rs) as a runnable caller. Supply `stage::preview_note` with borrowed fictional archive bytes and an explicit `SourceId`. Keep the resulting opaque pending decision in native memory. Its one-based ordinal is meaningful only in this archive. Drop it or call `cancel()` to discard. After a separate affirmative decision, call `approve(current_bytes)` once. The caller must supply the actual current archive. This in-memory API cannot detect external file changes on its own. Any byte difference consumes the decision without returning a note.

Only approval returns a typed `sample::SessionNote`. Compare both fields in memory. Do not log or serialize these strings, pending data or identifiers. The pending value holds the validated fields privately alongside a borrow of the reviewed bytes. Dropping it does not guarantee memory erasure. There is no write, retry, source retirement or durable receipt.

## Supported subset

The [1PUX format](https://support.1password.com/1pux-format/) scopes item UUIDs to vaults and defines personal vault type P. This intentionally narrow fixture uses version 3, account attributes containing only a UUID, and vault attributes containing only UUID and type. Use unescaped 26-character ASCII IDs with uppercase letters for accounts, lowercase for vaults and items, and optional digits 2 through 7. All siblings must have unique identifiers within their parent. Matching is exact across all three levels. Titles and ordinals never grant selection.

The same bounded planner checks every file stream. Only a retained report row with a note target, one title and one body qualifies. The general report counts the item UUID as one unmapped field. The closed decoder accounts for that specific field as identity and allows no further losses. A selected item must have UUID, active state, category 003, optional false trash flag, overview containing only title and details containing only notesPlain. Extra fields, including empty collections, are refused. The native sample limits are 128 UTF-8 bytes for a title and 8192 for a body. Both must contain non-whitespace text. Control characters are refused except tab and LF in the body. Preserve accepted strings without trimming or normalization.

## Limits

The first 128 retained loss rows are the maximum staging scope. Valid exports can contain additional metadata or more items. This fixture deliberately refuses unreviewed shapes. No real exports are qualified. A future desktop flow must separately address trusted selection, consent, session cancellation and safe handoff.
