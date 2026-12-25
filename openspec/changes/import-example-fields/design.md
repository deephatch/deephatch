## Context

The sample deliberately models a small subset of each format. The [pinned importer](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/importer/src/importers/onepassword/onepassword-1pux-importer.ts#L539-L658) reads 1PUX field IDs `cardholder`, `ccnum`, `expiry`, `firstname`, `lastname` and `email`. The [value types](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/importer/src/importers/onepassword/types/onepassword-1pux-importer-types.ts#L105-L140) support string, creditCardNumber and numeric monthYear. Bitwarden’s [card](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/common/src/models/export/card.export.ts) and [identity](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/common/src/models/export/identity.export.ts) definitions establish the JSON property names.

## Goals / Non-Goals

Prove exact, reversible representation of each built-in example in the current session record model. Real archive mapping, arbitrary financial or identity data and credential transfer remain out of scope.

## Decisions

Keep the original four decisions and append card and identity as rows five and six. Rebuild the plan on lookup. Pass only the selected native variant, without serialization or debug output. Retain the separate note helper. The desktop host must bind each selection to a current preview, reject replay and clear all state on lock.

Require one ordered, three-field section for either structured 1PUX example. The ordinary loss report must defer exactly the category, one title and three fields. Only the independent closed fixture decoder may account for these findings. Additional losses, extra values or mismatched types block the handoff. The general archive planner still defers these categories.

Accept only a twelve-zero prefix and four decimal digits, a two-digit month and a year in 2000–2099. Preserve first and last names without trimming and allow only the editor’s short ASCII alias at example.invalid. Reconstructing the source values must require no guesses.

## Native selection and renderer

This change supersedes the earlier one-note-per-source restriction in the sample import and temporary editing changes. Eligibility and replay protection now apply to each pair of source and one-based ordinal. A successful addition consumes that pair until lock, even if the copy is edited or removed. Adding the same ordinal from the other source remains possible.

Both private import wrappers share the adapter. Preview returns six value-free rows with individual imported flags and a random token if choices remain. A fresh preview replaces the previous token. The native owner permits only the expected note position for that source (1 for 1Password or 2 for Bitwarden), card 5 and identity 6, each with matching type and mapping and no omissions. The guide leaves native authorization unchanged.

The renderer presents radio buttons only for eligible rows and starts with no selection. Add selected sends the session, source, token and ordinal to the existing confirmation command. A matching confirmation consumes the token before native handoff. The adapter reparses the fixed source, checks the selected variant and uses the same validation and 25-item limit as manual creation. Only successful insertion marks the pair as added. The host returns an ID, and the renderer refreshes the list and selects the copy with details hidden. An ambiguous response requires a fresh preview.

Closing the dialog discards the renderer token. A new preview, successful snapshot change or lock invalidates pending native authority. Lock also discards all temporary copies and per-row history. Default and live clients remain outside both import paths.

## Risks / Trade-offs

These fixtures omit optional metadata and require fixed field order. Their success cannot establish support for live exports. Keep originals until separately verified.
