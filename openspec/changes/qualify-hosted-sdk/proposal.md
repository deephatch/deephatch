## Why

Issue #4 needs hosted evidence that the reviewed SDK fork builds on supported hosts. Target-filtered dependency reports alone cannot confirm compilation or execution of the offline unit tests.

## What Changes

- Add an optional manual workflow for protected main on the three existing hosted runner images.
- Check the SDK source and selected dependency graph, then run the offline client tests and supported debug builds.
- Leave the required checks, live access boundaries and distribution gates unchanged.

## Capabilities

### New Capabilities

- `hosted-sdk-qualification` covers manual development checks for the reviewed synthetic SDK consumer.

## Impact

A new workflow and Python helper consume the existing standalone manifests. The workflow requires no vault credentials or new secrets. No application code or rulesets change.
