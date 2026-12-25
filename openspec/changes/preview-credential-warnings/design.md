# Migration warnings in the synthetic preview

## Data boundary

Only the built-in fictional records demonstrate these warnings. The markers have no usable signing keys or OTP secrets. They do not establish what any real export contains. The native sample decoder recognizes the fixed shapes and the shared wrapper maps typed omissions to static codes. Preview rows contain only ordinal, kind, mapping, omissions, collision and imported status.

| Source | Review-only Login | Ordered omissions |
| --- | --- | --- |
| 1Password | 2 | credentials, history, hotp, passkey |
| Bitwarden | 1 | credentials, totp, passkey |

The renderer supplies fixed advice beside each reviewed Login. Keep the original authenticator available. Avoid advancing an HOTP counter for a migration check. Re-establish and verify TOTP with the service. Register and test a replacement passkey before removing existing access. Row 7 retains its general warning about what the sample cannot transfer.

## Enforcement

Any omission prevents native eligibility, even on an otherwise eligible Login. Validate the complete selection before calling the item provider. A batch containing a blocked row adds nothing. Preserve the existing source, session, preview, duplicate and capacity checks. Only the eligible Secure Note, Card, Identity and Login can be added. The optional sample code display remains separate.

## Verification

Use the existing import-preview, shared wrapper and native host tests with both embedded sources. Check exact row codes and counts, blocked batch rejection before handoff, renderer guidance, and selection of eligible examples. No real exports, credentials, authentication or server activity are needed.
