## Why

The Mac power observer brings in dispatch 0.2.0 through nsworkspace. The #4 notice review found an MIT declaration but no verified package-specific permission text in the archive or its pinned source tree. The Mac app already uses dispatch2 0.3.1.

## What Changes

- Retain the upstream wrapper and MIT notice in a private local package. Substitute the queue type in its termination helper, drop two unused imports and remove the redundant unsafe block around the termination call.
- Verify upstream source equivalence, reject the old package in desktop locks and hosted active graphs, and refresh the nine Cargo metadata projections.

## Capabilities

### New Capabilities

- `mac-workspace-dependency` covers provenance and isolation of the modified Mac dependency.

## Impact

The native local host and Quick Access on macOS use the modified dependency. The default desktop, platform subscriptions and SDK pin remain unchanged. No notice review is closed for previously built artifacts.
