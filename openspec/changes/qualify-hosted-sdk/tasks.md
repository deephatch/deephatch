## 1. Implement the optional hosted gate

- [x] 1.1 Add failing tests for the trigger, permission, provenance, graph and host command boundaries.
- [x] 1.2 Add the manual workflow and locked verification helper. Document invocation and evidence limits.
- [x] 1.3 Validate the tests, actionlint, strict OpenSpec and the repinned manifests and lockfiles without launching a build.

## 2. Collect hosted evidence after integration

- [x] 2.1 Dispatch from protected main after merge. Record the exact SHA, run link and per-host outcomes under #4.

[Run 51740849888](https://github.com/deephatch/deephatch/actions/runs/51740849888) passed all three jobs on signed main commit `7993b12baf98bd1ffcf09f71f357ab1b0fa82329`. Each OS passed two synthetic-client library tests. macOS built `native-live` and `mac-quick-access`. Linux built `native-live`. Windows ran library tests only. No app launched. This evidence applies only to that commit. The reader revision requires a new dispatch.
