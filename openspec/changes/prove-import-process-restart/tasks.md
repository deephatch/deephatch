## 1. Test the process boundary

- [x] 1.1 Exercise both lost replies with separate processes using the existing synthetic model.
- [x] 1.2 Assert stable request counts across repeated restarts and fail closed on stale checkpoints and conflicting observations.
- [x] 1.3 Run `cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline --test resume_model` locally.
- [x] 1.4 Confirm hosted Linux, macOS and Windows results on the exact branch head.

## 2. Separate future qualification

- [ ] 2.1 Verify real server reconciliation guarantees, protected storage and fault handling before any live transfer.

## Hosted evidence

The [Foundation matrix](https://github.com/deephatch/deephatch/actions/runs/51720446085) passed on [PR #92](https://github.com/deephatch/deephatch/pull/92) head `0e567e52508c5955b507a81e6c04a5c9f02bf330`. All three jobs checked out test merge `0b5ef91a041c754f6a8464bdcf3ae5ecda025478`. Its tree `d7a32bb4dc14be369799c0cf09a23426feafcbc5` exactly matches the branch head.

[Ubuntu 24.04](https://github.com/deephatch/deephatch/actions/runs/51720446085/job/159885590462), [macOS 26.7.3](https://github.com/deephatch/deephatch/actions/runs/51720446085/job/159885590436) and [Windows Server 2025](https://github.com/deephatch/deephatch/actions/runs/51720446085/job/159885590028) each reported 13 resume model tests passed, including all three process restart tests. Only the subprocess worker entry point was ignored by the outer harness. These results cover synthetic checkpoints and simulated responses only.
