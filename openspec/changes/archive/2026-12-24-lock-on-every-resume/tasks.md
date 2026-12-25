# Tasks

[Lifecycle issue #28](https://github.com/deephatch/deephatch/issues/28) records independent review of the [#39 implementation](https://github.com/deephatch/deephatch/pull/39). The baseline covers how the native owner handles delivered events. Physical lock, sleep and wake, actual desktop notification delivery, rendering and platform clipboard cleanup still need release evidence.

## 1. Native lifecycle events

- [x] 1.1 Add synthetic tests for OS session lock, suspend, and resume, including missing suspend and a delayed second resume after reauthentication.
- [x] 1.2 Add synthetic tests for independent display sleep, a current timeout, and stale or foreign timeout permits.
- [x] 1.3 Dispatch classified events through the existing lock path on the native owner and verify cancellation, index release, late publication rejection, and conditional clipboard cleanup.

## 2. Verification and merge

- [x] 2.1 Run `cargo test --locked --offline --test vault_service` on the implementation branch. All 10 tests passed at `876d757`.
- [x] 2.2 Confirm the implementation branch documents synthetic verification and the remaining platform release checks.
- [x] 2.3 Confirm the native implementation has merged before applying this delta to the baseline.

Git ancestry confirms [876d757](https://github.com/deephatch/deephatch/commit/876d7576e329ca78d122a4e02c5d0a48a6b129b6) reached main through [integration PR #56](https://github.com/deephatch/deephatch/pull/56) at `5e72d83`. The ten lifecycle tests passed again at `a367632` with the command in 2.1.
