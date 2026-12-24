# Bitwarden Cloud qualification

The [versioned qualification matrix](bitwarden-cloud-matrix.json) starts with zero results. All Cloud cases are unverified in both regions. This plan requires no account, backend, or network connection for its offline validation. It tracks [#29](https://github.com/deephatch/deephatch/issues/29) and implements the qualification planning portion of the [desktop architecture](deephatch_cross_platform_desktop_client_architecture.md).

## Setup for a future authorized run

1. Record the authorized region, account owner, allowed cases, and run window in the tracking issue. Provision a dedicated account in each approved region using the official Bitwarden client and a test mailbox controlled by the operator. Use isolated client profiles and independently created accounts for US and EU. Keep credentials, recovery codes, and any optional API keys outside the checkout and outside the evidence. [Bitwarden server regions](https://bitwarden.com/help/server-geographies/)
2. In the official client, configure separate synthetic account profiles for PBKDF2 and Argon2id within the [DeepHatch KDF policy](kdf-policy.md). Seed one personal Secure Note with title `Cloud qualification note` and body `Synthetic DeepHatch compatibility check`. Record the initial item count locally and confirm the note with the official client. Record the verification method in use and keep new-device protection enabled. Where the run includes two-step login, set up the approved factor on the dedicated account. [Bitwarden KDF documentation](https://bitwarden.com/help/kdf-algorithms/) · [Bitwarden two-step login documentation](https://bitwarden.com/help/setup-two-step-login/)
3. Use a reviewed, explicit opt-in Cloud harness when one exists. Pin the DeepHatch and SDK revisions and retain the dependency lockfile. Review the SDK's Cloud client configuration for the chosen region, including its identity and API origins and redirects. Require normal HTTPS verification and constrain credential and token delivery to the approved origins. Verify Cloud auth, salt provenance, response shape, and service routing through the Cloud SDK path. Keep Vaultwarden's fixture CA, routes, salt exception, and rejection parsing confined to its loopback tests. The existing [SDK exception](../KNOWN_ISSUES.md) covers synthetic development only.
4. Run offline controls first. Then run the approved Cloud cases from a clean profile, one region and one platform at a time. Scope the initial Cloud run to read-only authentication and one-note sync. Halt and record the run as blocked on an unsupported challenge or service throttling. At teardown, lock, sign out or revoke through the official client, and remove the local test profile. Retire any temporary API keys and delete disposable Cloud test data according to the recorded account owner's authorization.

## Case procedures

| Matrix case | Expected result |
| --- | --- |
| `password-pbkdf2`, `password-argon2id` | Sign in to each account separately and confirm native session publication after the expected challenge. Record which KDF and numeric parameters the SDK observed. Acceptance requires that KDF's policy bounds and unchanged salt provenance. |
| `personal-note-read` | Synchronize read-only once, compare the native Secure Note title and body to the fixture in memory, and verify the Cloud item count and contents remain unchanged in the official client. Record only comparison outcomes. |
| `wrong-password` | Make a single intentional wrong-password attempt against the authorized account from a clean profile. Confirm the Cloud SDK reports credential denial and that no unlocked state, sync, or cache entry results. Classify challenge, timeout and rate-limit failures separately. |
| `two-step-login` | Confirm an incomplete or cancelled challenge never publishes a session. Start a fresh attempt and complete the configured factor. Record coverage for that method only. |
| `api-key-login` | Use a separately authorized temporary personal API key. Verify login and any separate unlock step independently, then revoke the key. Mark the case blocked if the appropriate flow is unavailable. |
| `lock-and-suspend` | After the note read, lock the client and check that the prior permit cannot read. Repeat with a fresh session and OS suspend where supported. Record local access denial separately from server logout. |
| `origin-and-tls-rejection` | In the offline Cloud harness, inject an account/region mismatch, untrusted certificate, and unexpected redirect. Verify fail-closed behavior and zero forwarding of credentials or bearer tokens to an unapproved origin. |
| `invalid-prelogin-rejection` | With mock responses, verify malformed metadata, unsupported KDF parameters, and incompatible salt provenance fail before derivation and prevent sign-in. |
| `interrupted-auth-and-sync` | Inject network errors and delayed completions after lock, suspend, or cancellation. Verify no session or stale plaintext is published and no invalid snapshot replaces an accepted one. |
| `item-write-round-trip`, `incremental-sync` | In a separately authorized synthetic write run, create, edit, and delete a disposable item in the tested client and verify through the official client. Apply an official-client change and verify that subsequent sync observes it. Confirm unsupported fields are preserved on edits. |
| `organization-permissions` | In a dedicated synthetic organization, verify the authorized member can read a fixture collection and a member without access receives no collection contents. Verify permission removal in a subsequent sync. |
| `attachments`, `notifications` | Test synthetic file upload and download, limits and retries, and confirm the primary bearer stays on the authorized API origin. Independently verify a notification prompts a validated sync and an unavailable notification connection falls back to bounded polling. |

Offline failure injection uses dummy inputs and synthetic endpoints. Live controls use the authorized fixture account and normal Cloud behavior.

## Evidence and interpretation

Append a matrix result for each executed case and configuration. Record the Cloud region, observation date in UTC (`YYYY-MM-DD`), and service build from trusted Cloud metadata. Use `unreported` if the build is unavailable and scope the finding to the observed date and region. Offline results use null for region and service build. Also record the exact 40-character DeepHatch and SDK commits, OS version and architecture, outcome, and the evidence issue or comment. Describe the opt-in command or manual sequence, account profile type, applicable KDF parameters and challenge method, expected and actual outcomes, and any skipped assertions in that issue. For cases that use a transport, record which approved origins the harness observed and the assertions that verified delivery stayed within them.

A result is `passed` only after every assertion for that case passes. Use `failed` for an unmet assertion and `blocked` for an unavailable prerequisite. Missing results are unverified. Keep output to case IDs, categorical statuses, versions, and aggregate assertions. Exclude account identifiers, raw responses, headers, credentials, keys, tokens, codes, salts, vault contents, and captures that show any of them.

Evidence covers the reported case and configuration. Re-run after changes to the harness, DeepHatch, SDK, or observed Cloud behavior. Vaultwarden results carry no Cloud coverage. A pass here qualifies the synthetic test case only. Release decisions remain governed by the architecture and SDK qualification in [#4](https://github.com/deephatch/deephatch/issues/4).

Validate the documentation link and matrix format offline from the repository root:

```sh
python3 -B -m unittest discover -s tests -p test_bitwarden_cloud_qualification.py -v
```
