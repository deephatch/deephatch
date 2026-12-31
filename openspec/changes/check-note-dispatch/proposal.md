## Why

The #30 editor could dispatch an old draft after its selected note changed. Only a trusted caller compared the new observation with the opening snapshot.

## What Changes

Require a new snapshot at the only dispatch entry point. Compare it before opening a pending attempt. Preserve a changed-revision draft for explicit reconciliation and revoke unusable baselines.

## Impact

The offline Rust editor and its callers change together. No transport, desktop write path, default permission or server policy changes.
