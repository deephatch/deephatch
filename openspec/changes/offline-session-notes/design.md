## Context

The fixture starts with five items. The renderer gets summaries and an opaque session token. A selection permits explicit detail publication only in the current snapshot.

## Goals / Non-Goals

Support made-up Secure Notes for one offline unlock. No filesystem store, sync, editing, import, account operation, memory-erasure guarantee or real credentials.

## Decisions

Only the offline demo registers the create command and signals UI availability. Local-host and benchmark builds exclude the command. The packaged caller, focus, document, generation, mutex and token gates apply. The owner rejects unexpected fields, blank values, invalid controls, oversized UTF-8 input and more than 25 total items. Allow line feeds and tabs in the body. Trim the title and preserve body text. Generate a random item ID natively.

Build a fresh snapshot before installing it through the current permit. Clear prior visible IDs and selection. Return only the ID. Serialize creation with navigation, refresh results and select the ID with the note still masked. A dialog describes the session lifetime and returns focus to the result or the create action. Escape continues to lock.

## Risks / Trade-offs

Rebuilding a snapshot temporarily copies data. The small item and byte caps bound this cost. Discarding a snapshot and clearing form values on lock cannot erase every runtime allocation. An unconfirmed create is never automatically retried. The user can inspect the list. Late replies must not reopen the view.
