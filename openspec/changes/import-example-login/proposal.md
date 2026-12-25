## Why

Issue #73 adds a complete, synthetic Login to each built-in import exercise. The existing Login rows have incomplete coverage and must stay blocked.

## What Changes

- Append a seventh decision to each preview and enable a temporary Login copy from that row only.
- Show an authentication warning alongside every Login decision, including blocked rows.
- Preserve the existing one-use confirmation, replay limits and masked display.

## Capabilities

### New Capabilities

- `import-example-login` extends the session handoff to two fixed Login examples.

## Impact

Both private sample import wrappers share this path. No new file access, dependencies, authentication operations, server writes or persistent state.
