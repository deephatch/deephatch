## ADDED Requirements

### Requirement: Local pilot with Actions disabled

DeepHatch SHALL keep GitHub Actions disabled during the local pilot and execute only reviewed, immutable revisions using trusted launchers outside the workloads. Host preflight SHALL be passive until the applicable execution gates pass.

#### Scenario: A commit is pushed or a pull request opens during the pilot

- **WHEN** GitHub receives a push or pull request event
- **THEN** it SHALL launch no Actions job and SHALL create no Actions cache, artifact, or hosted runner usage

#### Scenario: An untrusted revision is requested

- **WHEN** the local launcher receives a fork revision, a same-repository revision without authorization, or a SHA that no longer matches the approved candidate
- **THEN** it SHALL execute no repository code and SHALL record no successful acceptance evidence

#### Scenario: Host preflight is incomplete

- **WHEN** a host's capacity, isolation, or Advoura priority gates remain unverified
- **THEN** the host SHALL receive only passive preflight and SHALL run no pilot job

### Requirement: Advoura priority and physical-host admission

DeepHatch SHALL run at most one job per physical host, including jobs inside containers and VMs. DeepHatch SHALL require a current lease supported by fresh, complete Advoura queue and running signals and healthy host pressure signals before launch and throughout execution. Advoura runners SHALL remain untouched.

#### Scenario: Two jobs request different environments on one physical host

- **WHEN** a Mac job and its ARM Linux Docker job, or an Acer Linux Docker job and its Windows VM job, both request execution
- **THEN** only one job SHALL hold the physical-host lease and run

#### Scenario: Advoura activity or host pressure appears

- **WHEN** Advoura queues or runs work, the host crosses a configured pressure limit, either signal becomes invalid, or the lease expires
- **THEN** the launcher SHALL reject new jobs and the watchdog SHALL revoke any active lease
- **AND** only DeepHatch work SHALL be terminated within the tested bound, with no successful result accepted after revocation

#### Scenario: Teardown cannot be verified

- **WHEN** DeepHatch cannot confirm that its workload has stopped within its tested bound
- **THEN** it SHALL quarantine the affected execution boundary, keep that host offline, and record an unsuccessful result

### Requirement: Native platforms and isolated workspaces

Required evidence SHALL use native macOS on the Mac, native x64 Linux in a nonprivileged Docker container on Acer, and native Windows in Acer's existing VM. Mac native ARM Linux in Docker SHALL be supplemental. DeepHatch SHALL use no architecture emulation and SHALL use no Pigpen capacity or storage. Each job SHALL operate within a separate DeepHatch identity, disposable workspace, and isolated cache policy.

#### Scenario: A new job runs after a prior job finishes or is canceled

- **WHEN** the launcher admits another job
- **THEN** it SHALL use a fresh execution boundary with no access to the prior job's workspace, shared runner state, control credentials, privileged Docker socket, production or personal data, or signing material

#### Scenario: The Mac has insufficient storage or loses the external SSD

- **WHEN** internal free space falls below its verified threshold, or the designated external SSD is missing, replaced, unhealthy, unmounted, or below its verified threshold
- **THEN** the Mac SHALL refuse or revoke jobs and SHALL keep workspace, cache, temporary, and Docker data from falling back to internal storage

#### Scenario: Acer's I/O or Windows isolation remains unverified

- **WHEN** unexplained Acer I/O pressure remains or host or guest headroom is unverified
- **THEN** Acer SHALL remain offline for DeepHatch jobs
- **AND** Windows SHALL remain offline until an independent guard demonstrates no coexecution with Advoura

### Requirement: Owner-only interim merge and exact-SHA evidence

DeepHatch SHALL remain private with JT as the sole person authorized and able to merge or write to the target branch during the interim policy. Every merge SHALL have six distinct green results for Verify and Desktop preview on native macOS, x64 Linux, and Windows, and independent Astra approval recorded in a GitHub issue for the same exact candidate SHA. DeepHatch SHALL technically enforce the complete merge gate before expanding write or merge access.

#### Scenario: All required evidence matches

- **WHEN** the six native platform results and Astra approval all match the exact current candidate SHA
- **THEN** JT SHALL be able to merge using the approved interim policy

#### Scenario: Required evidence is stale or incomplete

- **WHEN** a required result or Astra approval is unavailable, unsuccessful, or refers to a different SHA
- **THEN** JT SHALL withhold merge even if supplemental ARM Linux passes

#### Scenario: Write or merge access would expand

- **WHEN** someone other than JT would gain write or merge access
- **THEN** DeepHatch SHALL first demonstrate technical enforcement that blocks stale or incomplete evidence and rejects an unauthorized evidence source

### Requirement: Conditional self-hosted Actions activation

Reactivation SHALL require proven repository-scoped runner access confined to trusted workflow definitions and reviewed exact revisions, a hosted dispatch block, and effective paid Actions controls. Each runner SHALL serve one job. An eligible revision SHALL execute each required suite and platform once unless a fresh authorized retry is requested.

#### Scenario: Repository controls or cost enforcement are unproven

- **WHEN** a workflow can dispatch hosted capacity, route an untrusted request, upload a cache or artifact, or incur paid Actions usage
- **THEN** Actions SHALL stay disabled

#### Scenario: Duplicate events arrive after cutover

- **WHEN** a push and pull request event name the same eligible commit
- **THEN** there SHALL be only one active attempt per suite and platform for that revision and no hosted fallback

#### Scenario: An activated control fails

- **WHEN** DeepHatch cannot enforce trust, Advoura priority, host isolation, or cost controls
- **THEN** DeepHatch SHALL pause intake, revoke its own runner leases, and return Actions to disabled
- **AND** the operator SHALL verify owner-only access or freeze merges before marking rollback complete
