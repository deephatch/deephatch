# Adopt Advoura-first self-hosted CI

## Why

DeepHatch's existing Verify and Desktop preview workflows target GitHub-hosted Linux, macOS, and Windows runners. Pushes and pull requests can both start the same suites. Move verification to existing hardware, with Advoura Forgejo first on shared capacity. Keep GitHub Actions disabled during a local pilot and consider repository-scoped self-hosted dispatch only after the controls are proven. [Issue #43](https://github.com/deephatch/deephatch/issues/43)

## Approved pilot

- Run the six required checks locally on native macOS on the Mac, native x64 Linux in Docker on Acer, and Windows in Acer's existing VM. Native ARM Linux in Docker on the Mac produces supplemental evidence. Run at most one DeepHatch job per physical host. The pilot uses no Pigpen workloads or storage and no architecture emulation.
- Start with passive capacity and isolation checks. Execute trusted commits only after the corresponding host passes its gates. The Mac's observed 11 GiB internal free space is below the proposed 15 GiB pilot threshold. Acer has unexplained I/O activity to resolve before admitting jobs.
- Keep the repository private and JT as the sole person able to merge during the pilot. Merge only after both suites pass on all three required platforms on the exact candidate SHA and Astra independently approves that same SHA in a GitHub issue. Require technical enforcement before expanding access.

## Approval and stop conditions

JT approved the interim owner-only merge policy and the local pilot subject to the admission gates in this design. Pause the affected host if Advoura needs capacity, priority signals are missing, the host is under pressure, or workspace isolation or cleanup cannot be proven. Preserve the manual gate and keep Actions disabled if repository-scoped self-hosted routing, the hosted dispatch block, cost controls, or automated merge enforcement cannot be verified. A new paid service, separate persistent backend, Pigpen use, or changes to Advoura runners fall outside the approved scope.

## Capabilities

### New capabilities

- `self-hosted-ci` defines local verification, Advoura priority, per-host safety, exact-SHA merge evidence, and prerequisites for eventual Actions activation.
