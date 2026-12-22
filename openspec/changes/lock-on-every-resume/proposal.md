# Lock on every system resume

## Why

The native service can lock on suspend, but a missed suspend notification can leave vault work authorized after wake. Handle each resume as a lock so search, sync, item reads, and clipboard writes from the prior session cannot publish after the native owner receives the event. [Issue #28](https://github.com/deephatch/deephatch/issues/28)

## What Changes

- Route classified OS session lock, system suspend, system resume, and current vault timeout events through the native lock transition.
- Require fresh vault authentication after every system resume, including delayed and duplicate notifications.
- Preserve access on display-only sleep and reject timeouts from a previous unlock or another service.

## Capabilities

### Modified Capabilities

- `native-vault-lifecycle` gains locking rules for trusted native lifecycle events and timeouts.

## Impact

The change extends the native `VaultService` event API and its synthetic lifecycle tests. Desktop event delivery, rendering, and OS clipboard integration require separate platform work before release.
