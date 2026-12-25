## Why

A screen recording can include values revealed in a vault window. Where a desktop supports capture exclusion, request it before showing any content.

## What changes

Enable Tauri window content protection in the sample and Local Vault configurations. Keep the existing reveal, masking and lock policies and event-only capabilities. Document unsupported capture paths and verify configuration in offline tests.

## Impact

The request covers the guarded native vault windows including sample variants. The locked shell, browser tests and unrelated windows are outside this change. No new dependency, permission or capture detection is needed.
