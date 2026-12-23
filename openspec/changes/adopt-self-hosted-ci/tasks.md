# Tasks

## 1. Passive preflights

- [ ] 1.1 Confirm the repository is private, Actions is disabled, no queued or running Actions jobs remain, and JT is the sole person who can merge or write to the target branch. Inventory access granted through teams, Apps, credentials, or bypass roles.
- [ ] 1.2 Measure Mac internal and external free space and existing storage use. Identify the physical volume and actual Docker image, disk, and temporary paths. Resolve the 11 GiB versus proposed 15 GiB internal headroom gap before a job starts.
- [ ] 1.3 Observe Acer I/O, CPU, memory, disk headroom, and Windows guest disk with passive checks. Identify the unexplained I/O and confirm an idle baseline across host and guest before any workload.
- [ ] 1.4 Identify complete read-only Advoura queue and running signals and verify freshness and scheduling coverage. Confirm the Windows no-coexecution prerequisite without changing Advoura runners. Leave affected capacity offline if those conditions are unproven.

## 2. Prove local execution controls

- [ ] 2.1 Prepare separate DeepHatch identities, disposable workspaces and execution boundaries, and isolated caches on the approved hosts. Verify architecture, host quotas, synthetic build inputs, nonprivileged Docker, and absence of control credentials and signing or production access.
- [x] 2.2 Connect the offline admission policy to the POSIX physical-host lock. Test separate orphan verification, post-lock snapshots, cross-process contention through cleanup, and persistent recovery holds using synthetic inputs.
- [ ] 2.3 Connect the live signal collectors, independent watchdog, and launcher. Exercise an unrelated Advoura job starting just before launch, invalid or stale Forgejo snapshots, host pressure, SSD disappearance, revocation, and bounded teardown on the approved hosts. Confirm only DeepHatch work stops.
- [ ] 2.4 Run Verify and Desktop preview on native macOS and Acer native x64 Linux and Windows only after their particular gates pass. Record six distinct results for the exact SHA. Run or record supplemental Mac ARM Linux separately without substituting it for a required result.
- [ ] 2.5 Record Astra's exact-SHA approval in the GitHub issue and have JT verify the six results, current candidate SHA, and owner-only access before any merge.

## 3. Evaluate a repository-scoped Actions cutover

- [ ] 3.1 Prove private, repository-scoped runner access restricted to trusted workflow definitions and exact reviewed revisions. Prove a hosted dispatch block, hard cost guard, and protected staging path with Actions left disabled until approved activation.
- [ ] 3.2 Implement and verify technical merge enforcement for the six exact-SHA results and Astra approval before expanding write or merge access. Validate a stale SHA, missing result, missing approval, and unauthorized source.
- [ ] 3.3 Verify one-job runner isolation, watchdog rechecks before assignment and execution, cancellation, and automatic intake deduplication. Rehearse pause and rollback with Actions disabled and owner-only merge control restored.
- [ ] 3.4 Obtain the activation decision, then verify the first eligible commit yields one run of each required suite on each required OS with no hosted fallback or metered uploads. Keep Actions disabled if any prerequisite fails.
