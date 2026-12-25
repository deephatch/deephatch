## Context

The upstream observer uses dispatch only to schedule termination of its own run loop. DeepHatch keeps Tauri's run loop and delegate. The desktop drops the stop sender and subscribes to system sleep, system wake and display sleep through NSWorkspace.

## Goals / Non-Goals

Remove the legacy package without changing event delivery or the session guard. Preserve the application's unsafe-code prohibition and keep the upstream unsafe Objective-C implementation isolated. This does not establish physical event delivery, screen-lock detection or permission to distribute a binary.

## Decisions

Use an optional macOS path dependency under the existing alias. A direct reimplementation would require new unsafe bindings in the desktop or a new observer implementation. The [vendored package](../../../vendor/nsworkspace-0.2.0/README.md) retains the existing API. Its termination helper uses the existing dispatch2 main queue. The local source omits the unused NSObjectNSThreadPerformAdditions and crate::monitor imports and the redundant unsafe block around app.terminate(None). The test reverses all four edits before comparing the upstream checksum.

The host still retains the monitor on the main thread and forwards events to the same worker. System sleep and wake revoke session authority independently of renderer scheduling. Display sleep alone remains distinct. No polling or new callbacks replace subscriptions.

Record the precise local path in the inventory and check that manifest before the hosted SDK fetch. The changed metadata projections are live-mac and quick-mac. Compare all four desktop locks, including wrappers whose optional features may be inactive. Keep all hosted job requirements and the SDK origin checks intact.

## Risks / Trade-offs

Local source needs explicit maintenance. Cargo's local path designation carries no registry checksum. Offline regression tests reconstruct upstream bytes and verify all four Rust files, the manifest and the MIT text. Keep the tested archive digest and record any future patch. Existing notice gaps for prior artifacts and other products remain open under #4.

## Validation

Run the source and lock tests, compare the generated inventory and inspect the active Mac graphs. Separately run the native local host tests and both Mac debug builds before relying on this change. A physical sleep or wake check remains a separate release requirement.
