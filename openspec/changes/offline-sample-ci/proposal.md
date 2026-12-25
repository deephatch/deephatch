## Why

Issue #62 covers session-only sample commands and the two synthetic import adapters. The existing locked preview build omits these feature-gated paths.

## What Changes

Run the native demo tests, sample import host tests, wrapper format check, wrapper tests and ordinary wrapper build in the existing hosted Ubuntu desktop job. Keep the existing synthetic renderer tests on each desktop platform. Verify the wrapper maps both built-in sources to the expected renderer codes and note handoffs.

## Capabilities

### Modified Capabilities

- desktop-preview gains offline sample regression coverage.

## Impact

The Linux desktop job does additional compilation. No new runners, dependencies, actions, permissions, credentials or runtime services are needed. The existing checks keep their names and triggers.
