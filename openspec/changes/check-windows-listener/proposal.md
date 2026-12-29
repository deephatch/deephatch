# Exercise a private Windows notification window

## Why

[Issue #28](https://github.com/deephatch/deephatch/issues/28) has a Windows message replay but no registration or callback evidence. Check whether a real window can register for its own session and deliver controlled messages to the native vault owner.

## What Changes

- Add a Windows-only synthetic test process to the existing desktop job.
- Share the scalar classifier with the desktop replay and exercise queued session and synchronous power messages.
- Check loss of the listener, teardown and registration again on the same thread.

## Capabilities

### Modified Capabilities

- `windows-lifecycle-replay` gains a Windows registration and delivery proof.

## Impact

The standalone test crate uses pinned Windows bindings and a narrowly scoped unsafe module. No product crate depends on it. No desktop permissions, runtime services, clipboard access, session changes or power actions are required.
