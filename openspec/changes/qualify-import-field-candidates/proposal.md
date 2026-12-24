# Show provisional import destinations and hidden-field losses

## Why

[Issue #31](https://github.com/deephatch/deephatch/issues/31) needs a useful mapping preview before any [migration](https://github.com/deephatch/deephatch/issues/7). A password-designated form type can conflict with a username designation. Section labels and concealed values also need explicit review before a transfer could lose context or expose a hidden field.

## What Changes

- Show proposed destination kinds and fixed field paths without exposing values.
- Withhold ambiguous or contradictory login candidates.
- Flag concealed values, section metadata and empty synthetic key markers.

## Capabilities

### New Capabilities

- `import-field-candidates` defines the provisional field projection and additional review codes.

## Impact

Only the isolated offline import preview and its synthetic tests change. No desktop linkage, network access, new dependencies, transfer or write approval.
