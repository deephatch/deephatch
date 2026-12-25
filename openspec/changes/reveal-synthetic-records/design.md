# Read-only projection

The wire adapter accepts optional card and identity objects on matching types. It checks each recognized envelope against the 4096-byte title limit. Unknown keys stay out of the projection. A missing object, missing or null field, or decrypted empty string contributes no value. Each present encrypted field must authenticate with the item's SDK key before the collection can be published.

The core owns fixed English labels and checks uniqueness, item kind, a limit of 512 UTF-8 bytes per value, and absence of control characters and blank values. Cards support cardholder name, brand, number, expiration month and year, and code. Identities support first and last names, email, phone, company, first address line, city, state, postal code and country. Other fields and record notes remain outside this read-only projection.

Only the native owner holds the snapshot. The renderer receives values on explicit reveal, which puts them in renderer memory. Hiding them clears presentation without promising memory erasure. The offline unlock reads demo-details.json. Direct publication of a synced snapshot never consults examples, even for matching titles or IDs.

The existing loopback fixture has zero populated fields on each of these two records. Populated encrypted coverage uses synthetic SDK round trips offline. Validation against populated live records remains open and requires a separately approved fixture change.

## Headless SDK-to-native reveal proof

The existing offline collection test compiles the desktop's selected-item projection by source path. The application gains no dependency on the probe. The desktop owner still checks the session token before invoking the projection. The proof uses a real vault permit and selections from title search. It checks the allowlisted JSON response before IPC, without starting Tauri or interacting with the pilot.

A second in-memory set of synthetic values differs from the demo details while keeping the same IDs and titles. The SDK encrypts the Card with the user key and the Identity with a wrapped item key. Check each label and value in order, including Unicode and leading zeros. Also exercise null, omitted and encrypted-empty values. A passing result covers neither renderer behavior nor server compatibility for populated records.

## Local Vault empty records

A successful reveal with no supported Card or Identity fields uses the existing status region to explain the empty response and point to DeepHatch Native Demo for filled examples. The hint is plain text. It does not switch apps or fetch sample data. A failed or invalid response remains masked and offers a retry. Hiding the details, changing selection or locking removes the guidance.
