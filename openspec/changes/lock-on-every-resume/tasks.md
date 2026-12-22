# Tasks

The native implementation and synthetic tests are verified at `876d757` and pending merge. Real desktop notification delivery, rendering, and clipboard cleanup still need platform release evidence. [Implementation PR #39](https://github.com/deephatch/deephatch/pull/39) · [Lifecycle issue #28](https://github.com/deephatch/deephatch/issues/28)

## 1. Native lifecycle events

- [x] 1.1 Add synthetic tests for OS session lock, suspend, and resume, including missing suspend and a delayed second resume after reauthentication.
- [x] 1.2 Add synthetic tests for independent display sleep, a current timeout, and stale or foreign timeout permits.
- [x] 1.3 Dispatch classified events through the existing lock path on the native owner and verify cancellation, index release, late publication rejection, and conditional clipboard cleanup.

## 2. Verification and merge

- [x] 2.1 Run `cargo test --locked --offline --test vault_service` on the implementation branch. All 10 tests passed at `876d757`.
- [x] 2.2 Confirm the implementation branch documents synthetic verification and the remaining platform release checks.
- [ ] 2.3 Confirm the native implementation has merged before applying this delta to the baseline.
