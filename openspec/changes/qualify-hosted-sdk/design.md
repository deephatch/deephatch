## Context

The synthetic client is cross-platform. Its private debug desktop wrapper reads Unix file permissions. The Mac Quick Access feature additionally needs macOS. A single hosted result cannot represent all three surfaces.

## Goals / Non-Goals

Exercise host-specific compilation and offline library tests. Keep the SDK out of required builds. Live interaction, Windows native wrapper support, the separate probes, TOTP, complete advisory clearance and release qualification remain outside this check.

## Decisions

- Restrict the job to manual dispatch on the protected main ref of the canonical repository and check out the event SHA with read-only permissions. A branch selection outside this scope skips the job.
- Pin action revisions and toolchains. Use fresh runners with no workflow caches, credential persistence or artifact uploads. Fetch dependencies with the checked-in locks. Cargo tree, test and build run offline.
- Check the direct SDK entries and both consumer locks against the reviewed fork revision before Cargo fetch. Reject extra Git sources and manifest overrides in local dependencies. Inspect the selected host graph with normal and build edges plus development edges for library tests. This distinguishes activated packages from inactive lock entries.
- Use the same target and feature for each graph and its command. Keep debug assertions even when omitting debug symbols. Never run the desktop binary or integration tests.

## Risks / Trade-offs

Cold builds cost runner time and need public package access. Keep the trigger manual and allow all matrix legs to report independently. Cargo offline mode restricts dependency resolution, not arbitrary process networking. The library tests use malformed input and synthetic records with no service provisioned. A passing run cannot establish live sign-in, approved distribution or a clean audit of other SDK graphs.
