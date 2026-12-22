## Why

The developer probe for the designated loopback fixture reads one Secure Note. Issues #22 and #23 supply a synthetic dataset and native collection browsing. An offline test can verify that the existing sync wire format reaches that native collection through the pinned SDK.

## What Changes

- Add a bounded offline projection for personal synthetic sync items.
- Verify SDK decryption and native browsing, title search, and locking with the dataset from #22.
- Preserve the existing one-note transport and desktop build.

## Capabilities

### New Capabilities

- `synthetic-sdk-browse` describes offline validation and native read of the designated synthetic sync fixture.

### Modified Capabilities

None.

## Impact

The fixture transport crate and the standalone SDK test target gain opt-in development code. The probe uses generated encrypted fields and a synthetic unlock record. The test uses no credentials, fixture provisioning, or network requests.
