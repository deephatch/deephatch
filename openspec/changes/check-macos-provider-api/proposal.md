## Why

[Issue #77](https://github.com/deephatch/deephatch/issues/77) needs a repeatable offline check of the Apple callback surface and a way to test refusal and invalidation without touching a real account.

## What Changes

- Typecheck registration, assertion and list overrides against the installed macOS SDK.
- Exercise the routing policy with synthetic state on the command line.
- Leave [end-to-end verification](https://github.com/deephatch/deephatch/issues/68) open.

## Capabilities

### New Capabilities

- `macos-provider-api` covers offline developer verification of request routing and denial.

## Impact

Only a developer script and Swift sources are added. No app target, entitlement, account, signing identity, operating system registration or new dependency is required.
