## Context

The existing one-shot loopback sync pins the transport and only selects one personal Secure Note. The native collection supports stable IDs, Secure Note details, and title-only views for unsupported kinds.

## Decisions

- Add a separate Cargo feature for the offline projection. Reuse the sync body cap, JSON duplicate detection, typed profile checks, and encrypted envelope framing.
- Accept up to 32 active personal records with distinct wire IDs. Accept Secure Note bodies and project only IDs, encrypted titles, and optional encrypted item keys for recognized unsupported item types. Reject unknown type codes and unsupported vault or item state.
- Validate the synthetic token unlock record independently of the sync document. Use the pinned SDK to unwrap the user key once, unwrap an item key when present, and decrypt the selected fields. Build the complete native collection before releasing it to the owner.
- Retain the existing native collection and session ownership rules. A locked owner denies old list, search, and detail operations.

## Verification

Use the checked-in dataset from #22 to simulate Vaultwarden's wire response. Verify shape failures and SDK failures separately. No live loopback operation or release qualification is required for this offline step.
