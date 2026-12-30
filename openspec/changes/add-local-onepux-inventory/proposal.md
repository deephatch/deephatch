## Why

Issue #122 needs an owner-controlled inventory before planning a 1Password migration. The existing sample command shows individual synthetic rows and takes no archive input.

## What Changes

Add a standalone offline command with sample and bounded standard input modes. Return counts only and explain provisional results, limits and handling of unencrypted input.

## Impact

The import-preview crate shares the existing planner and sample archive builder. No new dependencies, desktop permissions, extraction or destination writes.
