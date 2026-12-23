# Design

## Local pilot and merge policy

GitHub remains the private repository and issue tracker. Keep repository Actions disabled throughout the local pilot. The pilot uses no GitHub runners, workflows, cache uploads, artifacts, or hosted execution. Before running jobs, verify that JT alone has merge and target-branch write authority, including indirect access through teams, Apps, tokens, and bypass roles. SOL develops and fixes the change. JT manually compares the current candidate SHA with six successful native platform results and Astra's independent exact-SHA approval recorded in a GitHub issue before merging. A changed head or merge candidate requires new evidence. Missing, skipped, cancelled, mismatched, or failed results block merge. Require technical enforcement of the complete gate before expanding access.

A trusted local launcher outside the workload stages the verified immutable commit with checkout credentials stripped. Accept protected default-branch revisions or reviewed, exact same-repository PR heads. Verify origin, SHA, authorization, and current PR head independently of code in the checkout. Fork or untrusted revisions cannot run. Use clean workspaces, pinned inputs, and the existing workflow steps as the suite baseline. Preserve Verify's Python and Rust checks, including locked synthetic fixture suites, and Desktop preview's locked Node and Rust build and smoke-probe tests. Preinstall Linux WebKitGTK, xdo, and OpenSSL development dependencies without in-job sudo. GUI WebView release evidence remains separate where the current suite compiles and tests the probe without launching a WebView. Record suite, native OS and architecture, physical host role, attempt, exact SHA, result, and sanitized log references. Use the issue to record the six required results and independent review for the exact SHA.

## Host layout and execution gates

| Physical host | Native work | Admission gates |
| --- | --- | --- |
| Mac | Native macOS is required. Native ARM Linux in Docker is supplemental. | Recheck the inventory of 8 CPU, 24 GiB RAM, 11 GiB free internally, and 905 GiB on the designated SSD. The proposed minimum is 15 GiB internal and 50 GiB external. Keep the host offline for DeepHatch jobs while below either threshold. Identify the correct SSD by stable volume identity. Put DeepHatch workspaces, caches, temp files, toolchain state, and Docker backing storage used by the pilot on verified external storage. An absent, wrong, unhealthy, or unmounted SSD closes admission and revokes active jobs. Prove the workload and Docker storage cannot fall back to the internal volume. |
| Acer | Native x64 Linux in nonprivileged Docker and native x64 Windows in the existing `win11-builder` VM are required. | Investigate unexplained I/O using passive observation. Before any workload, identify the source, establish an acceptable idle baseline, and verify host and guest CPU, memory, disk headroom, quota enforcement, and pressure signals. The VM has 4 vCPU and 8 GiB RAM. Guest disk headroom remains unverified. Prove an independent Windows no-coexecution boundary with Advoura and keep Windows offline if the only signal is a periodically sampled idle state. Never stop or reset the shared guest for a DeepHatch cleanup. |

Use native architecture throughout. A lease is physical-host-wide, including Mac macOS and Docker, and Acer Docker and the Windows VM. The pilot uses no workload or storage on Pigpen.

Passive preflight means read-only inventory, observing existing queue and host signals, and assessing capabilities without job execution, VM starts, container launches, dependency installations, or load generation. Run diagnostics that create load, provision dependencies or isolation, and start builds only in the approved execution stage after passive gates pass. Test cleanup and runtime ceilings on just one host at a time before platform CI. Set per-host limits based on measured capacity and verify them under a bounded representative run. Treat the proposed disk minimums as startup gates and retain margin for OS and Docker growth.

## Operator preflight

From the repository root, run the passive inventory on the Mac and send it over SSH standard input to Acer. Set `MAC_EXTERNAL_VOLUME_UUID` to the expected external volume UUID and `ACER_SSH_TARGET` to the approved SSH destination. Use the verified Docker data path if it differs from the example.

```sh
rtk python3 -B ci/local/host_readiness.py --mac-external-volume-uuid "$MAC_EXTERNAL_VOLUME_UUID"
rtk ssh "$ACER_SSH_TARGET" 'python3 -B - --linux-docker-path /var/lib/docker' < ci/local/host_readiness.py
rtk python3 -B -m unittest discover -s tests -p 'test_*ci*.py' -v
```

From the repository root in an already-running Windows guest with authorized console access, run the passive guest probe in PowerShell.

```powershell
.\ci\local\windows_readiness.ps1
```

Review the JSON hold reasons and omit volume IDs from shared evidence. The probes report inventory only and always set `workload_authorized` to `false`. The offline tests exercise admission and merge decisions, including real cross-process lock contention and simulated crash recovery.

The admission context in `ci/admission.py` uses one POSIX lock per physical host from `ci/host_lock.py`. Configure one private directory on stable host-local storage for the trusted controller identity, outside all workspaces. Verify its ACLs at provisioning. Acer mediates the Windows target using the same lock as native x64 Linux. With the lock held, require a separate orphan check and collect complete Advoura and host observations using the same monotonic clock. Originally collected pre-lock snapshots fail admission. The context verifies cleanup before release and records an unfinished attempt in the private lock directory. A crash, unknown cleanup, or missed cleanup deadline leaves that record. Clear it through explicit recovery under the lock after trusted host-wide orphan and cleanup checks.

The context exposes rechecks for a future trusted launcher. An independent watchdog, live signal collectors and workspace teardown remain outstanding. Keep builds paused until those controls and the host gates are verified.

## Advoura priority and isolation

Use an existing read-only view of all queued and running Advoura Forgejo jobs. Validate completeness, pagination, scheduling transitions, and freshness. Treat unknown, stale, inconsistent, rate-limited, or missing observations and unhealthy host signals as busy. Acquire a DeepHatch lease per physical host, then recheck Advoura and host pressure immediately before launch. For an eventual GitHub runner, also recheck before making it available and at assignment. Renew the lease only while conditions stay safe. An independent watchdog revokes the lease if the launcher stalls or loses its signal.

When Advoura work appears, the host is under CPU, RAM, disk or I/O pressure, the required volume goes away, or the lease expires, stop admission and cancel only the DeepHatch process tree or execution boundary. Use bounded graceful termination followed by forced teardown. Verify deletion of DeepHatch-only workspaces and discard late success. If cleanup cannot be confirmed, quarantine that boundary and leave the host offline. Never pause, modify, drain, or reset an Advoura runner to make room. Finite observation and teardown latency are an unavoidable shared-host constraint. Windows must demonstrate an independently enforceable no-coexecution boundary without changes to Advoura scheduling before going online.

Proposed timings are 2-second samples, a 6-second complete-signal age limit, and a 10-second maximum from detection or lease expiry to confirmed teardown. Verify behavior under safe pilot load before adopting them. Establish host pressure thresholds in preflight and fail closed until the safety signals work. For eventual automated dispatch, propose a 30-minute maximum wait for capacity. GitHub's queue expiry is a backstop. [GitHub ephemeral runner and queue behavior](https://docs.github.com/en/actions/reference/runners/self-hosted-runners)

Use separate DeepHatch identities and disposable per-job workspaces. Any reusable cache is dedicated to DeepHatch, isolated from job writes by default, and kept separate by OS, architecture, and trusted build inputs. Keep control credentials, registration, GitHub tokens, signing material, personal and production data, and Advoura state outside the workload. Deny access to host administration, privileged Docker sockets, broad host mounts, and production networks. Use scoped network access to approved dependency sources and synthetic fixtures. Prove process, filesystem, and IPC isolation and cleanup on each platform. Shared hardware retains shared resource and failure domains.

## Conditional GitHub Actions cutover

Before enabling Actions, pin the trusted workflow definition to a protected ref and verify that the existing GitHub plan can restrict self-hosted runner access to the private repository and that definition. Treat labels as routing hints. Independently verify the allowed workflow identity, repository, exact revision, job attempt, and current admission lease before running a payload. Use disposable one-job runners with a credential-free build boundary. Stage and prove safe bootstrap with Actions disabled until controls are in place, so pre-existing hosted definitions cannot dispatch on push or PR. When enabled, remove the overlapping push and PR matrix paths and deduplicate run requests by immutable repository and SHA with one active attempt per suite and OS. [GitHub runner group access](https://docs.github.com/en/actions/how-tos/manage-runners/self-hosted-runners/manage-access)

GitHub currently lists self-hosted compute as free. Storage can be metered separately. Disable hosted and larger-runner dispatch, fallback, and Actions cache and artifact uploads. Verify a repository-scoped block on paid usage and a hard budget stop applicable to the repository before activation. Confirm that unexpected workflow revisions and bootstrap or rollback cannot consume hosted resources. Keep Actions disabled if the current plan cannot enforce these controls. [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions) · [GitHub budget controls](https://docs.github.com/en/billing/how-tos/set-up-budgets) · [Budget enforcement limits](https://docs.github.com/en/billing/concepts/budgets-and-alerts)

A future trusted controller could use an existing management environment and restricted storage for the admission journal and sanitized logs. Confirm placement, permissions, retention, and independent watchdog authority before activation. The approved pilot needs no paid service or separate persistent backend. Before expanding write or merge access, demonstrate technical enforcement of the exact-SHA acceptance gate, including authorized evidence provenance. An eligible implementation could use branch protection or a ruleset with a repository-scoped App check on the tested commit, rather than on a dispatch ref. If technical enforcement is unavailable, continue the approved private owner-only model. If trusted routing or cost control is unavailable, keep Actions disabled. [Required status checks](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches#require-status-checks-before-merging)

## Pause and rollback

Stop all affected DeepHatch admission and revoke its leases on a breach. Cancel and clean up only DeepHatch work and quarantine without proof of removal. Return GitHub Actions to disabled if it was enabled. Restore owner-only write and merge control or freeze merges if that control cannot be verified. JT withholds merge until the six exact-SHA platform results and Astra approval are present. Recheck resource, access, and priority evidence before reopening capacity. If repository settings cannot be updated, keep local admission paused and report rollback incomplete.
