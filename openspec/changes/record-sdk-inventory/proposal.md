# Record reproducible desktop dependency evidence

## Why

[SDK qualification #4](https://github.com/deephatch/deephatch/issues/4) needs a repeatable way to compare dependency sources, feature selections and declared license metadata across desktop targets without exposing workstation paths.

## What Changes

- Record the locked Cargo metadata projection for three feature selections and three target triples.
- Detect drift in lockfiles, sources, declarations, selected features and dependency edges.
- Separate Cargo metadata from active dependency trees, advisory scans and distribution review.

## Capabilities

### New Capabilities

- `desktop-dependency-inventory` defines the offline report and verification boundary.

## Impact

This adds development evidence only. Product dependencies and distribution gates remain unchanged.

## Mac Quick Access follow-up

Compare one active normal and build dependency tree against an external, pinned notice index. Keep the private evidence outside the repository and use synthetic packets in CI.

## Offline source provenance follow-up

The pinned packet checks recorded checksums. Add a separate read-only command to compare cached archive bytes, unpacked source files, packaged notice members and tracked SDK files with that evidence. Keep private materials external and leave application build graphs unchanged.
