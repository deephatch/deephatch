## Try the offline proof

Run the following from the repository root with the pinned dependencies cached. This builds a synthetic sync response in memory. No running server or personal password is needed.

```sh
cargo test --offline --locked --manifest-path crates/synthetic-client/Cargo.toml --features live-synthetic-collection --lib
cargo test --offline --locked --manifest-path crates/fixture-prelogin/Cargo.toml --features vaultwarden-offline-multi-sync-fixture personal_login
cargo test --offline --locked --test vault_browse synced_login
node --test tests/test_native_demo.cjs
```

The separate debug build uses `cargo build --locked --manifest-path src-tauri/native-live/Cargo.toml --features synthetic-logins`. Use it only with the designated disposable synthetic account. It requires three Secure Notes, a Card, an Identity and one or two additional personal Logins. The standard five-item fixture intentionally fails this check. The default build continues to require exactly the original counts. Neither build creates or modifies items. Counts are a shape check and cannot attest to record contents.

Search by title. Choose a result with the arrow keys and Enter. Use the item ID for duplicate titles. A supported item reads **Synced Login**. Activate **Reveal login and password** with Enter or Space to inspect the website, username and password. Activate it again to hide the fields. Escape locks the vault. Websites are inert text, even if they look like markup. Keep private information out of titles and IDs because both are visible before reveal.

## Admission

The [Vaultwarden 1.38.0 serializer](https://github.com/dani-garcia/vaultwarden/blob/1.38.0/src/db/models/cipher.rs#L354-L466) emits a legacy type 1 user cipher with a mirrored website. The multi-item decoder requires the existing synthetic profile, personal active scope, explicit zero reprompt, no collections or attachments and unique bounded IDs. A violation rejects the collection. The selected Login subset also requires explicit null folder and archive, true viewPassword and edit, and exactly true delete and restore permissions. These checks exclude restricted shapes. They confer no write access. The server reports the permissions and normalizes some metadata. The client cannot independently attest to stored server policy.

Only an encrypted username, password and single website with the identical encrypted value in both URI locations qualify. Unexpected properties, nonempty history, custom fields, notes, URI matching, extra websites, codes or passkeys leave the Login title-only. A malformed supported encrypted value, failed SDK decryption under the user or item key, or invalid field text fails the collection. No partial reveal or fallback occurs.

Core requires three ordered, nonblank UTF-8 fields of at most 512 bytes each, without control characters or Unicode line and paragraph separators. It preserves whitespace. Credentials are decrypted at unlock into the existing native in-memory collection and enter the renderer only on explicit reveal. The native search index uses titles only. Selection, session revocation and asynchronous results retain their existing checks. Hiding removes visible fields but cannot guarantee memory erasure. The encrypted fixture and renderer are tested separately. No physical or live Login sync is claimed.
