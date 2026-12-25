# Design

## Context

The serialized native owner already runs `VaultService::lock` and rejects stale completions. The desktop preview opens locked. Platform notification adapters, a trusted vault timer, and an unlocked desktop fixture are release follow-ups. [Native vault lifecycle](../../../specs/native-vault-lifecycle/spec.md) · [Desktop architecture](../../../../docs/deephatch_cross_platform_desktop_client_architecture.md)

## Goals / Non-Goals

**Goals**

- Apply a single revocation path and conditional clipboard cleanup for each locking event.
- Cover event ordering and permit reuse with deterministic synthetic tests.

**Non-Goals**

- Desktop notification adapters, deadline scheduling, renderer ordering, and native clipboard backends.

## Decisions

1. Dispatch a typed event on the owner that processes authentication and publishes results. Route OS session lock, suspend, resume, and an accepted timeout through `lock`. Reusing that path ensures revocation and cancellation happen before the clipboard cleanup attempt. Report whether the owner locked or ignored the event.
2. Lock for each resume on receipt. Process resume even when the owner never saw a suspend or fresh authentication completed before a delayed or duplicate resume. This avoids relying on paired notifications or an inferred sleep cycle.
3. Treat display sleep as independent of OS session lock, system sleep, and timers. Use the platform adapter's classification once it is available. A separately delivered locking event keeps its ordinary effect.
4. Check a timeout using the permit captured when it was scheduled. The trusted scheduler checks its deadline before dispatch. The owner checks the original permit at dispatch and leaves session state and the clipboard alone if the permit is stale or belongs to another service.
5. Keep the existing synchronous publication checks. Any deferred native effect must return to the owner with the original permit before it runs. The clipboard backend still needs to prove ownership before clearing.

## Risks / Trade-offs

- A delayed second resume can lock immediately after successful authentication. Requiring another authentication is the chosen behavior for every resume.
- The effect starts when the owner handles the event. Synthetic tests can verify owner ordering and rejection of late work. Release evidence must verify real notification delivery, render cleanup, and conditional clipboard behavior on macOS, Windows, and GNOME.
