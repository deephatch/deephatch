## Trigger policy

The current main ruleset requires Foundation and Desktop build on ubuntu-24.04, macos-15 and windows-2025. Filter the push event at the workflow boundary. Run PR events without base or path filters. Keep every job unconditional so a skipped job cannot satisfy a required check.

| Event | Required matrices |
| --- | --- |
| Feature push without a PR | None |
| Feature push with one open PR | One pair via synchronize |
| Draft or ready PR opened or reopened against any base | One pair |
| PR edited, including a base change | One pair |
| Push to main | One pair |

An edit can be a title or body change. Accept the extra run to cover base retargeting without conditional jobs. Preserve separate main evidence even when its commit has already been tested in a PR. Leave clipboard-specific execution unchanged. The repository has no merge queue. Revisit triggers before enabling a queue or renaming main.

## Verification

Run the Python checks locally. Inspect hosted events for a feature push, a PR and a main merge during normal delivery. Confirm all six required contexts on the PR and main.
