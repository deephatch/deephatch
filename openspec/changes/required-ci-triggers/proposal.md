## Why

Pushing to a same-repository branch with an open PR currently launches two copies of each three-platform matrix. The PR build exercises integration with its base.

## What Changes

Limit push triggers for Verify and Desktop preview to main. Retain all PR bases and cover edits so stacked PRs can be retargeted. Use the standard macOS 26 Apple Silicon image as a capacity fallback for both matrices. Keep all six jobs, their OS-specific names and the independent synthetic clipboard proof.

## Capabilities

### New Capabilities

- required-ci defines event coverage for the two required matrices.

## Impact

Standalone feature pushes lose automatic matrix feedback until a PR opens. Draft PRs provide early feedback. The two macOS check names follow the new runner label. The change leaves repository permissions and rulesets untouched. Align required check names separately before merging.
