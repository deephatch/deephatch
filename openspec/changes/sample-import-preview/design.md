## Boundary

The new sample entry points take only a source enum. Both examples are embedded at compile time. The import commands accept no export bytes, paths, item ordinals, names or mapping overrides. Existing inventory functions for testing arbitrary synthetic 1PUX bytes remain separate.

Each fixture is limited to 16 KiB of JSON, 32 levels of nesting and 32 items. The byte limit applies before parsing and the count limit before returning rows. Source titles and note bodies eligible for handoff are nonblank, contain no control characters and take at most 128 and 4,096 UTF-8 bytes respectively. No memory erasure guarantee is made.

## Mapping and omissions

The 1Password example builds a version 3 ZIP in memory. The existing archive and loss planner runs first. Require a single account and vault and restore source order after loss prioritization. Check a candidate against the planner's title and note fields. Archived items, history and document metadata carry explicit reasons. Unknown losses fail the example.

The Bitwarden example uses a narrow plaintext JSON subset. Require an unencrypted envelope with empty folders. Check the declared item type against its object, including the plain Secure Note subtype. Reject unsupported shapes, extra projected keys and duplicate projected keys. Credentials and unsupported dictionaries are opaque and excluded in full. Custom fields and history hold the entire item for review. These fixtures do not establish compatibility with arbitrary real exports.

Each row shows its source ordinal, kind, decision and all applicable omission categories. Counts refer to affected items in each category, so one item may contribute to several counts. A review or unsupported decision excludes the entire record, including its title. Only the Secure Note decision proposes mapping the source name or title and note body. Multiple eligible notes fail closed. A separate explicit action rechecks the selected built-in source, requires one eligible note and returns it to the native caller. The desktop caller must enforce active sample-session authority, clear state on lock and avoid replay.

## Desktop host and replay boundary

The standalone `src-tauri/sample-import` package owns the parser dependency and a separate lockfile. The opt-in desktop host takes two native callbacks restricted to a source enum. Only this wrapper supplies them. It uses the ordinary offline demo window, packaged document checks and session owner. The command handlers compile out of the normal sample, live host and search benchmark.

A focused, ready sample WebView with the current session can request a preview. A fresh 128-bit token binds the last preview to that session and source. The native owner serializes confirmation with lock and snapshot changes. A newer preview or successful manual note creation invalidates the old token. Confirmation consumes a matching token before revalidation, so failure requires a fresh preview. The preview token binds requests and does not prove a human gesture. The UI requests separate confirmation.

On success the native owner publishes a new snapshot using the existing 25-item limit, clears prior selections, records the source as used and returns only the generated item ID. Replaying a successful request or previewing the already-used source cannot add another copy. Search can show the title. Only an explicit reveal following selection returns the body. Lock drops the snapshot, tokens and per-source history. No IPC response echoes source fields or errors during preview or confirmation.

## Offline verification

Run from the repository root with locked dependencies cached.

```sh
cargo run --manifest-path crates/import-preview/Cargo.toml --locked --offline --example sample_preview
cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline
```

Each example has four records. Expect one eligible note, two records for review and one unsupported type. The console prints counts and fixed codes only. Parser and contract tests exercise malformed projections, over-limit inputs, ambiguous records and exact omission categories.
