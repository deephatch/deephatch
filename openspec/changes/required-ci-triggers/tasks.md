## 1. CI trigger coverage

- [x] 1.1 Check the current required contexts and repository policy.
- [x] 1.2 Scope the two push triggers to main and retain PR events on all bases.
- [x] 1.3 Test event declarations, runner labels, permissions and unconditional jobs.
- [x] 1.4 Document draft feedback and separate clipboard checks.
- [x] 1.5 Verify actual event counts and hosted contexts during PR and main delivery.

## 2. Apple Silicon capacity fallback

- [x] 2.1 Pin both matrices and test expectations to the standard macOS 26 arm64 runner.
- [x] 2.2 Confirm both hosted jobs pass and verify matching ruleset contexts separately before merge.

## Hosted evidence

For [PR #92](https://github.com/deephatch/deephatch/pull/92) head `0e567e52508c5955b507a81e6c04a5c9f02bf330`, the Actions run list contains one [Verify](https://github.com/deephatch/deephatch/actions/runs/51720446085) and one [Desktop preview](https://github.com/deephatch/deephatch/actions/runs/51720445742) pull request run. No push run appears for that feature SHA. At main merge `d0b39e0dc24666713eea73112ca2e1e6e60718e7` there is one [Verify](https://github.com/deephatch/deephatch/actions/runs/51721045447) and one [Desktop preview](https://github.com/deephatch/deephatch/actions/runs/51721045421) push run. Both events scheduled Foundation and Desktop build for ubuntu-24.04, macos-26 and windows-2025. This verifies trigger counts and job names on one delivery, without inferring results for other event types.

For the runner change in [PR #56](https://github.com/deephatch/deephatch/pull/56), [Foundation](https://github.com/deephatch/deephatch/actions/runs/51681955717/job/159759305359) and [Desktop build, attempt 2](https://github.com/deephatch/deephatch/actions/runs/51681955772/job/159768524100) passed on macOS 26.7.3 with aarch64 Rust 1.89.0 and 1.100.1 respectively. Both checked out test merge `fd42edcb80471aeadb4ced147db274852778b8a3`, matching head `4032816fdd13d1a8e922aa7e1e1597f7624c648e` at tree `31cf6b367e485d2a859d0f2d35cfe7315a3ef8ad`.

[Ruleset revision 64536321](https://api.github.com/repos/deephatch/deephatch/rulesets/30454669/history/64536321) was active at 23:36:32 UTC on 24 December 2026, before the 23:36:47 UTC merge. It required all six matching contexts in strict mode from GitHub Actions (integration 15368). [Issue #17](https://github.com/deephatch/deephatch/issues/17) records the corresponding integration.
