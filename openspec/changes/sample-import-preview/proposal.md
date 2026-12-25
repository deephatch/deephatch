## Why

Issue #59 asks for a safe way to understand what a transfer would include before any vault data is moved. Two fixed examples can exercise review decisions without real exports or a server.

## What Changes

- Project synthetic 1Password 1PUX and Bitwarden plaintext JSON examples into bounded, value-free decisions.
- Offer a separate native action that returns only the single unambiguous synthetic Secure Note for the current sample session.
- Provide an offline console proof with source totals, category counts and affected-item counts.

## Capabilities

### New Capabilities

- sample-import-preview describes the synthetic preview and explicit session handoff.

## Impact

Extends the isolated import-preview crate without adding dependencies. A separate debug-only wrapper connects both fixtures to the offline native demo. The desktop and local Vaultwarden manifests and lockfiles keep their existing dependency graphs. The source examples are private build inputs. There is no new file picker, user input path, server call or durable import.
