## Why

Issue #70 needs a separate review warning for counter-based one-time passwords. Testing a migrated code can move a counter and disrupt access.

## What Changes

- Report explicit HOTP URI types inside recognized synthetic 1PUX OTP values.
- Retain existing OTP and ambiguity findings and explain how to preserve access.

## Capabilities

### New Capabilities

- `review-counter-otp` adds a value-free, per-field HOTP finding.

## Impact

Only the offline loss review and fixed one-time password guide change. No new dependencies, credential import, code generation, counter state or server calls.
