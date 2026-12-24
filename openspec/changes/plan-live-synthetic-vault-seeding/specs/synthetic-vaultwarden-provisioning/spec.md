## ADDED Requirements

### Requirement: Isolated synthetic provisioning

The development provisioning workflow SHALL require explicit opt-in and use a supported route. It SHALL target a dedicated local Docker Compose project with its own loopback HTTPS origin, verified fixture CA, account, state directory, network, and data and TLS volumes. It SHALL pin Vaultwarden by version and digest and preserve the standing fixture's runtime hardening. It SHALL accept only the checked-in synthetic manifest as vault input.

#### Scenario: Provisioning targets the disposable project

- **WHEN** the developer invokes the workflow on the intended local Docker context after notifying JT of the additional service and the effective configuration passes isolation checks
- **THEN** the workflow can use only the dedicated multi-item account, origin, state, and resources
- **AND** the standing one-note project's resources and credentials remain untouched

#### Scenario: Isolation cannot be verified

- **WHEN** the context, origin, TLS trust, project name, effective configuration, or resource ownership fails an isolation check
- **THEN** the workflow stops before provisioning or resetting and reports a fixed diagnostic

### Requirement: Operator notice and approval

The developer SHALL notify JT before starting the additional local service. Any proposed relaxation of fixture hardening or user-facing tradeoff SHALL require explicit owner approval.

#### Scenario: A proposed provisioning route would relax fixture hardening

- **WHEN** a proposed route requires a change such as temporarily enabling signups
- **THEN** the developer obtains explicit owner approval before implementing the exception

### Requirement: Repeatable synthetic item identities and content

The workflow SHALL provision the manifest's five personal items. It SHALL verify their exact logical contents and map each manifest ID to its server-assigned item ID within the current disposable generation. The workflow SHALL mark a generation ready only after complete read-back.

#### Scenario: Duplicate titles and Unicode survive live read-back

- **WHEN** read-back checks a complete generation
- **THEN** it finds three Secure Notes, one card, and one identity
- **AND** selecting the identically titled notes by distinct IDs returns their respective bodies after reordering
- **AND** the Unicode title and body exactly match the manifest

#### Scenario: Provisioning is repeated

- **WHEN** a repeat invocation finds a verified generation that still matches the manifest
- **THEN** it verifies the existing items without creating duplicates or changing their server IDs

#### Scenario: Initialization is incomplete or unexpected items are present

- **WHEN** a partial run, unexpected items, or content drift is detected
- **THEN** the workflow does not mark the generation ready or add more items
- **AND** reports that an approved reset is required without printing contents, credentials, or raw responses

### Requirement: Scoped disposable reset

The workflow SHALL require approval for destructive reset, validate the exact project resources and state path again before deletion, serialize against provisioning, and refuse ambiguous or foreign resources.

#### Scenario: An approved project reset completes

- **WHEN** the named multi-item project and its resources pass the reset checks and the operator reprovisions
- **THEN** the fresh generation has equivalent logical data and a newly verified ID mapping
- **AND** existing standing one-note resources, state, and origin are preserved
