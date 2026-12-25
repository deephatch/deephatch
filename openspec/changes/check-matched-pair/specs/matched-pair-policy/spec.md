## ADDED Requirements

### Requirement: Match one current pair

The offline policy SHALL compare independently supplied client and server artifact identities, server family, protocol and a current nonzero generation. It SHALL return only a diagnostic assessment.

#### Scenario: No trusted or current match

- **WHEN** approval or evidence is absent, an identity is unknown, the pair differs, or the generation is zero or stale
- **THEN** the assessment blocks without selecting a fallback
- **AND** restoring identical builds after rollback does not revive old evidence

#### Scenario: Unsupported target or protocol

- **WHEN** matching inputs specify upstream Vaultwarden, Bitwarden, an unknown provider, an unknown protocol or reserved v2
- **THEN** the policy blocks even if all consistency checks are present

### Requirement: Limit protocol v1 scope

The policy SHALL report a synthetic v1 match only for a matched temporary Vaultwarden fork and DeepHatch pair, a personal Secure Note body operation, and complete consistency evidence.

#### Scenario: Complete synthetic evidence

- **WHEN** the requested body-only operation has current evidence for exact revisions, all writers, rotation safety and related changes
- **THEN** the policy can report a synthetic match without emitting a request or authorizing vault access

#### Scenario: Incomplete guarantees or another operation

- **WHEN** any required guarantee is absent or the operation is outside the v1 scope
- **THEN** the assessment blocks even for an otherwise matching pair
