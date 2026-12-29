# Package a native synthetic vault demo

## Why

The default locked shell and the standalone browser demo exercise separate pieces of the client. Issue #25 needs a packaged native window that exercises browsing and session boundaries together with the checked-in synthetic fixture.

## What changes

- Add an opt-in native demo with keyboard-first search, item selection, and explicit note reveal.
- Bind the demo to the native session owner and the five-item synthetic dataset. Start the window locked and clear rendered data when the session ends.
- Keep the locked desktop preview as the default build.

## Capabilities

### New capabilities

- `native-synthetic-demo` describes the packaged development demo and its session boundary.

## Private packaging diagnostics

For [#4](https://github.com/deephatch/deephatch/issues/4), keep local paths out of wrapper diagnostics and add a separate read-only candidate check for the local home directory.
