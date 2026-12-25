## Why

Issue #65 asks for a searchable Login example that illustrates how a user can inspect credentials safely in the offline sample.

## What Changes

- Add one fixed fictional Login to the ordinary and import-enabled samples.
- Hide all three values until the user explicitly reveals the login and password.
- Keep the five-record live fixture and its support boundaries unchanged.

## Capabilities

### New Capabilities

- offline-sample-login covers the native fixture, masked view and detail lifetime.

## Impact

The offline client starts with six items, leaving room for 19 additions within its 25-item limit. No external authentication, write, clipboard, autofill or navigation capability is added.
