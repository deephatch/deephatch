## Why

The renderer tests for #140 use synthetic IPC. The ordinary sample build cannot prove that a packaged WebView reaches the native ZIP adapter and opens the correct copy.

## What Changes

- Run the existing sample import smoke separately after the ordinary Ubuntu wrapper build, under the hosted private GNOME harness.
- Require exact archive and native focus-loss success evidence. Reject an ordinary pass without archive coverage.

## Capabilities

### Modified Capabilities

- `desktop-preview` adds required runtime evidence for the fictional archive flow.

## Impact

Only the smoke harness and CI change. No live accounts, real archives, new product commands, release artifacts or additional permissions.
