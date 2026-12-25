## Why

[Issue #33](https://github.com/deephatch/deephatch/issues/33) has measurements for native search and IPC. Neither includes updating the result list or checking which result receives keyboard focus.

## What Changes

Extend the dedicated offline search smoke with a second session through the actual renderer. Preserve the original IPC queries and sample counts. Add a separate timing series and verify in-document keyboard navigation, visible results and final lock.

## Capabilities

### New Capabilities

- `rendered-sample-search` measures the warm WebView result path using synthetic data.

## Impact

Only the existing opt-in benchmark changes behavior. No live service, new dependency, global event injection or clipboard interaction is involved.
