## ADDED Requirements

### Requirement: Self-hosted orchestration and cost controls

DeepHatch SHALL orchestrate Verify and Desktop preview in its private GitHub repository, using only dedicated self-hosted capacity. It SHALL block GitHub-hosted dispatch, paid Actions usage, cache uploads, and artifact uploads during pilots, normal operation, and recovery.

#### Scenario: A matching self-hosted runner is unavailable

- **WHEN** a trusted revision has no eligible runner on a required OS
- **THEN** the job SHALL wait only up to the controller's allocation deadline, SHALL end without a successful result on expiry, and SHALL never run on GitHub-hosted capacity

#### Scenario: The cost guard cannot be verified

- **WHEN** hosted execution is enabled, the applicable billing stop is unverified, or a proposed workflow enables metered uploads
- **THEN** the controller SHALL keep CI paused and the merge gate SHALL block

### Requirement: Trusted, deduplicated revision intake

The controller SHALL verify the exact revision, repository, workflow definition, and execution authorization before it exposes a runner or starts the workload. It SHALL reject untrusted pull request or fork revisions and SHALL authorize at most one active attempt per suite and OS for each revision.

#### Scenario: Push and pull request events overlap

- **WHEN** notifications and redeliveries identify the same eligible commit
- **THEN** Verify and Desktop preview SHALL each run once per OS unless a separately authorized retry is requested

#### Scenario: Fork, unapproved branch, or alternate workflow

- **WHEN** a request comes from a fork, lacks authorization for its exact head, or would use a workflow outside the allowed protected definition
- **THEN** it SHALL execute no repository code on the runners and SHALL satisfy no required check

#### Scenario: A pull request head changes

- **WHEN** the head moves after approval or after dispatch
- **THEN** the controller SHALL reject that authorization for the new head and SHALL exclude results from the superseded head from the merge check

### Requirement: Advoura priority

A DeepHatch runner SHALL start and continue only under a current admission lease backed by complete, fresh evidence of an idle Advoura Forgejo queue and no running Advoura work. The controller SHALL verify this evidence before making the runner available, at assignment, and before launching the workload. It SHALL monitor throughout the lease without changing Advoura runners.

#### Scenario: Advoura is busy or the signal is unsafe

- **WHEN** Advoura has queued or running work, or either signal is incomplete, unavailable, stale, or contradictory
- **THEN** DeepHatch SHALL reject admission and SHALL leave the affected platform's required result unsuccessful

#### Scenario: Advoura work arrives during assignment

- **WHEN** a fresh Advoura signal ceases to show idle after runner registration and before starting the workload
- **THEN** the controller SHALL revoke the lease and the runner SHALL execute no repository code for that assignment

#### Scenario: Advoura work arrives or the lease expires during execution

- **WHEN** Advoura work is observed, the priority signal becomes invalid, or the watchdog detects lease expiration
- **THEN** DeepHatch SHALL stop admitting jobs, cancel and tear down only the DeepHatch workload within its tested bound, discard any late success, and leave Advoura dispatch and cleanup untouched

#### Scenario: Teardown cannot be verified

- **WHEN** the controller cannot confirm cleanup within its bound
- **THEN** it SHALL quarantine the affected execution boundary, keep the host offline, and fail the pending check when GitHub is reachable
- **AND** a check that cannot be updated during an outage SHALL block merge and be reconciled as failed after recovery

### Requirement: Disposable runner and host admission controls

Each runner SHALL accept one job and use a disposable workspace and execution boundary separate from the trusted controller and other runners. The workload SHALL have no access to controller or runner credentials, signing material, production data, personal data, or privileged host interfaces. The controller SHALL keep each host offline until its resource limits, isolation, priority behavior, and cleanup have been demonstrated.

#### Scenario: Consecutive jobs run on a host

- **WHEN** a second job starts after its predecessor finishes, fails, or is cancelled
- **THEN** it SHALL start in a fresh boundary with no access to the predecessor's files, processes, credentials, or runner registration

#### Scenario: Linux runner starts

- **WHEN** the Linux pilot starts a job
- **THEN** its nonprivileged container SHALL have enforced maximum allocations of 4 CPU and 8 GiB, preinstalled build prerequisites, and no privileged Docker socket, host administration access, or Advoura state mounts

#### Scenario: The Mac external workspace is unavailable

- **WHEN** the designated SSD is missing, replaced, unhealthy, unmounted, or below the verified free-space threshold
- **THEN** the Mac SHALL refuse new jobs and revoke active jobs without writing job data to the internal drive

#### Scenario: Windows exclusivity is unproven

- **WHEN** Windows guest disk headroom is unverified or there is no validated guard against Advoura and DeepHatch running concurrently
- **THEN** Windows SHALL remain offline with no use of a hosted fallback

### Requirement: Platform checks and Astra acceptance

The required merge check SHALL combine six distinct successful native results for the exact candidate revision and Astra approval for that same revision recorded in a GitHub issue. The six results SHALL comprise Verify and Desktop preview on each of Linux, macOS, and Windows. The check SHALL be published by the authorized source on the actual tested revision.

#### Scenario: Evidence matches the merge candidate

- **WHEN** all six runs succeed on the exact candidate revision and the issue records Astra's approval of that same revision
- **THEN** the authorized source SHALL publish the successful check linked to those results and that approval

#### Scenario: Evidence is missing, stale, or comes from a different source

- **WHEN** any result is absent, skipped, cancelled, failed, or for a different revision, or Astra has not approved that exact revision in the issue
- **THEN** the merge check SHALL block
- **AND** a check published by a different source SHALL fail to satisfy branch protection

### Requirement: Safe bootstrap and rollback

The rollout SHALL require explicit JT approval, safely stage the protected workflow on self-hosted capacity, and keep a blocking merge gate through cutover. Recovery SHALL return DeepHatch to paused admission without enabling hosted runners or changing Advoura runners.

#### Scenario: Bootstrap would launch a legacy hosted workflow

- **WHEN** an ordinary push, pull request, or dispatch during bootstrap could start a legacy hosted job
- **THEN** the operator SHALL stop before triggering it and keep CI paused until the hosted dispatch block is verified

#### Scenario: An enabled pilot fails a constraint

- **WHEN** a pilot cannot enforce trusted routing, Advoura priority, isolation, or cost controls
- **THEN** the affected capacity SHALL stop accepting work, only DeepHatch jobs and resources SHALL be torn down or quarantined, and missing required evidence SHALL keep merge blocked

#### Scenario: Rollback begins while a required check is green

- **WHEN** a repository-wide rollback starts with a previously successful check still on a candidate revision
- **THEN** the operator SHALL pause local admission and use repository protection to freeze merges independently of the controller before marking rollback complete
