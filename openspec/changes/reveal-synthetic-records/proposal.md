# Reveal selected synthetic card and identity fields

## Why

[Issue #57](https://github.com/deephatch/deephatch/issues/57) needs a way to inspect card and identity examples while keeping values out of search and result lists.

## What Changes

- Open supported encrypted fields through the same SDK key context as each title.
- Publish fields only for an explicit reveal of a selected record.
- Supply separate populated offline examples and preserve empty records on the local fixture.

## Capabilities

### New Capabilities

- `synthetic-record-details` covers read-only card and identity details.

## Impact

The synthetic sync decoder, SDK adapter, native browse model, desktop demo and renderer gain bounded details. This adds no dependency, write, clipboard command or live provisioning change.
