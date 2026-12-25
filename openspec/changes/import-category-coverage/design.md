## Context

[1Password’s category catalog](https://support.1password.com/item-categories/) lists 22 categories. The [1PUX format](https://support.1password.com/1pux-format/) identifies items by categoryUuid and illustrates Login. The [pinned Bitwarden 1PUX type definitions](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/importer/src/importers/onepassword/types/onepassword-1pux-importer-types.ts#L31-L52) provide 21 exact category codes. These are compatibility evidence for a synthetic inventory, not a promise about future exports.

## Goals / Non-Goals

Provide static labels, meaningful review actions, current sample capabilities and destination requirements. Keep real import, credential use and OS provider support out of scope.

## Decisions

Use `coverage::CATEGORIES` as the single mapping table. The desktop picker displays labels, creation and display status, preservation limits, backend requirements and actions. It must omit parser IDs. The sample supports the masked Login example from #65. Only Secure Note, Credit Card and Identity are session-creatable. No category authorizes a real transfer.

Crypto Wallet and custom templates have no verified ID in this evidence. The catalog describes them separately. Do not infer them from an unknown code, title, label or item content. Count unknowns without retaining their identifiers. Preserve the four existing aggregate fields and expose exact per-category counts for the whole input. Newly recognized additional categories still require manual review. Existing candidate rules remain limited to active Login and Secure Note fields.

For section values, `totp` and `sshKey` appear in the [pinned field types](https://github.com/bitwarden/clients/blob/6fdd01bf2bdcee11012e77942ebdff66062b3296/libs/importer/src/importers/onepassword/types/onepassword-1pux-importer-types.ts#L120-L138). Treat `otp`, `passkey` and `recoveryCodes` as synthetic warning markers only. Count each risk once per field, even in mixed or repeated values. Keep an ambiguity warning. Flag an SSH category lacking a recognized key marker. Never infer recovery codes from arbitrary text or expose private key material. Manual review also covers attachments, concealed fields and history.

[1Password’s export guidance](https://support.1password.com/export/) limits passkey export to mobile Credential Exchange on supported iOS or Android apps. Desktop users should register replacements at each service and verify sign-in before retiring the original method. A marker only indicates a field name. Its absence establishes nothing. Always offer the review guides. Architecture section 3.3 continues to gate OS provider work.

The sample import host accepts a guide request containing only the current session token. Its wrapper projects static text into a typed response without source IDs or decoded records. Reading the guide leaves the pending preview untouched. The renderer keeps confirmation disabled until Back restores the original preview, then drops guide content. Lock discards both views and invalidates outstanding replies. A separate focusable reading region supports keyboard scrolling on small windows.

## Risks / Trade-offs

Vendor categories and export capabilities can change. Revalidate the linked sources before changing the table. Marker checks cannot detect secrets inside free text. Review counts can overlap and do not establish preservation or usability.
