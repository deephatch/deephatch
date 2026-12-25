## Scope

The 17 forms below join the original five sample editors. The guide now allows temporary creation for all 22 named categories. The existing four import mappings and seven rows per source stay unchanged. Neither Custom nor Unknown has a creation schema. Crypto Wallet has a sample editor but no verified source identifier. The fixed guide examples remain illustrations and do not populate forms.

## Schema

The record payload contains only `kind` and `values`. The native schema assigns labels by position. Each value must be a nonblank string of at most 128 UTF-8 bytes without control characters. Preserve surrounding spaces in otherwise valid values. Bold labels denote masked inputs in the editor. All details start hidden in the selected-item view.

| Category | Wire kind | Required fields in order |
| --- | --- | --- |
| Document | `sample_document` | Format, Description |
| API Credential | `sample_api_credential` | Service, Scope, **Token** |
| Bank Account | `sample_bank_account` | Institution, **Account number**, **Routing number** |
| Crypto Wallet | `sample_crypto_wallet` | Wallet, Network |
| Database | `sample_database` | Host, Username, **Password** |
| Driver License | `sample_driver_license` | Holder, Region, **License number** |
| Email Account | `sample_email_account` | Address, Incoming server, Outgoing server |
| Medical Record | `sample_medical_record` | Provider, Record type |
| Membership | `sample_membership` | Organization, Level, **Member ID** |
| Outdoor License | `sample_outdoor_license` | Permit type, Region, **Permit number** |
| Passport | `sample_passport` | Holder, Issuing country, **Passport number** |
| Reward Program | `sample_reward_program` | Program, Tier, **Member ID** |
| SSH Key | `sample_ssh_key` | Purpose, Host |
| Server | `sample_server` | Host, Username, **Password** |
| Social Security Number | `sample_social_security_number` | Name, Issuing agency, **Identifier** |
| Software License | `sample_software_license` | Product, Edition, **License key** |
| Wireless Router | `sample_wireless_router` | Network, **Network password**, **Admin password** |

Document, Crypto Wallet, Medical Record and SSH Key have only the two metadata fields shown. There is no input for attachments, key material, recovery phrases or clinical content. Free text still depends on people using fictional data. These forms cannot detect a secret pasted into an ordinary label.

## Session boundaries

The sample uses the existing temporary record commands and 25-item collection limit. The title appears in summaries. Only explicit reveal or an authorized edit exposes values to the renderer. Reject unknown kinds, extra properties, missing or surplus values and type changes. The owner invalidates a pending import preview on successful creation. Existing selection, revision and lock rules apply to editing and removal.

No additional form invokes the password generator, signs requests, opens sites, reads files or transfers data. Only Login and Password retain the existing generator. Lock clears temporary items, drafts and visible fields. This exercise makes no claim of persistent storage or secure memory erasure.
