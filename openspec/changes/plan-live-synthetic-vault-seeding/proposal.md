# Provision an isolated live synthetic vault

## Why

The offline dataset exercises duplicate-title selection, Unicode, and unsupported item kinds. The qualified one-note Vaultwarden fixture supports a different proof and its reader enforces a one-note limit. A dedicated multi-item vault gives the live browsing work repeatable data while preserving that qualification. [Provisioning issue #22](https://github.com/deephatch/deephatch/issues/22) · [Live browsing issue #23](https://github.com/deephatch/deephatch/issues/23)

## What Changes

- Propose an opt-in disposable Docker Compose project, HTTPS origin, CA, account, and data volume for the multi-item workflow.
- Define provisioning, independent read-back, and reset criteria for the checked-in synthetic manifest.
- Add an offline preflight that checks the manifest and records the pinned standing fixture as a compatibility and isolation baseline.

## Capabilities

### New Capabilities

- `synthetic-vaultwarden-provisioning` defines isolation, dataset verification, and reset for the development fixture.

## Impact

This change proposes fixture provisioning and its handoff to issue #23. Notify JT before starting the additional local service. Obtain explicit approval for any security relaxation, user-facing tradeoff, or destructive reset. The existing one-note Compose file, credentials, data, and probe keep their current behavior. Production and desktop dependency graphs gain no fixture dependencies.
