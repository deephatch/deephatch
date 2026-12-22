# Tasks

Begin implementation and rollout only after JT explicitly approves the proposal.

## 1. Prove prerequisites with runners offline

- [ ] 1.1 Inventory the legacy triggers, required checks and sources, protected refs, and GitHub Actions settings. Verify a repository-scoped hosted dispatch block and hard cost controls against the current plan. Record the safe bootstrap route.
- [ ] 1.2 Identify the supported read-only Advoura queue and running signal. Verify coverage and freshness against real scheduling transitions without changing Advoura runners. Document the Windows no-coexecution proof or leave Windows offline.
- [ ] 1.3 Confirm approved controller placement, App permissions, protected workflow routing, audit storage and retention, and watchdog authority. Confirm no new paid service or separate persistent backend is needed.

## 2. Build and exercise the controls

- [ ] 2.1 Implement exact-revision intake, trust verification, protected workflow dispatch, per-job admission leases, and duplicate suppression. Verify fork, untrusted same-repository branch, unexpected workflow revision, stale head, duplicate event, and replayed attempt cases.
- [ ] 2.2 Exercise admission races, busy and stale Forgejo responses, controller and runner failures, watchdog revocation, cleanup escalation, and queue deadlines with synthetic work. Demonstrate that failure affects only DeepHatch and that the required check blocks without a runner.
- [ ] 2.3 Build the merge evidence path. Verify six distinct results and Astra approval from the issue on the same tested revision. Exercise stale results, missing approval, non-green jobs, and a result from the wrong check source.

## 3. Pilot one platform at a time

- [ ] 3.1 Linux. Verify the isolated image with preinstalled prerequisites, one-job teardown, 4 CPU and 8 GiB ceilings, disk limits, and Advoura-first behavior. Run Verify and Desktop preview with synthetic inputs.
- [ ] 3.2 macOS. Recheck internal and external disk headroom and prove isolated identity and workspace behavior. Exercise missing and disconnected SSD cases. Run both suites only after the host meets the limits.
- [ ] 3.3 Windows. Measure disk and host headroom, verify the safety proof for no coexecution, and demonstrate isolated job cleanup without resetting the shared guest. Run both suites only after the proof passes.

## 4. Cut over and confirm recovery

- [ ] 4.1 Disable legacy hosted dispatch before bootstrap, then run the protected staged workflows using only admitted self-hosted capacity. Rehearse moving required checks while keeping the merge gate blocking.
- [ ] 4.2 Record six green native job results for the exact cutover commit and independent Astra approval for that commit in the issue. Verify the trusted check source before activation.
- [ ] 4.3 Activate deduplicated intake and verify a push and PR update for one eligible commit yield one run of each suite per OS. Verify the usage report and absence of hosted jobs, caches, and artifact uploads.
- [ ] 4.4 Rehearse pause and rollback. Record bounded DeepHatch teardown, quarantine behavior, and the repository merge freeze when the controller is unavailable or an earlier check is green.
