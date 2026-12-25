## Why

An in-memory pending save disappears on process exit. An offline driver that creates a fresh editor on restart could dispatch again despite an unknown result.

## What changes

Extend the synthetic Rust editor with an optional Unix restart guard for one trusted, serialized driver. Persist only an idle or pending byte. Tighten body validation to reject controls except tab and line feed. Exercise interrupted and completed saves in fresh processes.

## Impact

The default editor remains memory-only. No account, live endpoint, deployment, new dependency, real vault persistence or production write authorization is involved.
