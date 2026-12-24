## ADDED Requirements

### Requirement: Required cross-platform CI

Verify and Desktop preview SHALL run Foundation and Desktop build respectively on `ubuntu-24.04`, `macos-26` and `windows-2025` with the runner label in each check name on main pushes and on PR open, synchronize, reopen and edit events for every base branch.

#### Scenario: Feature branch update

- **WHEN** a contributor pushes a new commit to a feature branch with one open mergeable PR
- **THEN** the PR event triggers both matrices and the feature push event triggers neither

#### Scenario: Stacked PR

- **WHEN** a mergeable PR targets a feature branch or is edited to target main
- **THEN** both matrices run with all six required contexts

#### Scenario: Main update

- **WHEN** a commit reaches main
- **THEN** both matrices run independently of prior PR results
