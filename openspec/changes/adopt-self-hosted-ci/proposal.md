# Adopt Advoura-first self-hosted CI

## Why

DeepHatch currently targets GitHub-hosted runners for Verify and Desktop preview on Linux, macOS, and Windows. Pushes and pull requests can both start the same suites. Keep GitHub Actions as the orchestrator for the private repository, run each suite once per eligible commit on existing hardware, and give all existing Advoura Forgejo work first claim on shared capacity. [Issue #43](https://github.com/deephatch/deephatch/issues/43)

## What changes

- Keep all six native platform results as merge evidence. SOL develops and fixes the change. Independent Astra (GPT-6.3) approval must be recorded in a GitHub issue for the exact tested commit before merge.
- Admit only verified, trusted DeepHatch commits to disposable one-job runners. A controller outside the jobs checks Advoura's queue and running state before admission and throughout execution. It stops DeepHatch work when the signal becomes busy or unavailable.
- Pilot Linux on Pigpen, macOS on the Mac, and Windows on Acer, one host at a time. Windows needs proof it cannot run alongside Advoura. The Mac has 11 GiB of internal space free against a proposed 15 GiB pilot minimum. Any host that fails its gates stays offline and missing results block merge.
- Prevent hosted dispatch and paid Actions usage. Keep Actions cache and artifact uploads disabled.

## Capabilities

### New capabilities

- `self-hosted-ci` defines trusted intake, Advoura priority, native platform evidence, cost controls, and pause and recovery behavior.

## Approval requested

JT's explicit approval of this proposal authorizes implementation and staged pilots within these limits. It covers repository-scoped GitHub Actions and required-check configuration, a DeepHatch-only controller and narrowly scoped credentials in the existing management environment, and disposable runner setup on the named hosts. Publication of the proposal does not authorize these changes. Regular admission starts only after all rollout gates pass, including six green platform checks and Astra's issue-recorded approval for the exact rollout commit.

Stop and return to JT before changing an Advoura runner, applying policy to another repository, provisioning a new paid service or separate persistent backend, or changing any trust, priority, or cost requirement. Pause affected capacity if a rollout gate fails. Roll back to paused CI with merge blocked if repository controls or the controller cannot enforce the policy.
