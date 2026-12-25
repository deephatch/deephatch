//! Offline SDK development probe: opt-in only, synthetic data, no networking.
//! Not linked by the DeepHatch application; see README.md and KNOWN_ISSUES.md.
//! This file is the reviewed handoff probe with the test-only modules made
//! unconditional so the whole target is gated by the opt-in feature instead
//! of per-module cfg(test) attributes.
#![forbid(unsafe_code)]

use {serde_json as _, url as _}; // Pins constrain the candidate graph; the probe does not use networking.

mod adapter;
mod adapter_tests;
mod collection_tests;
mod hotp_tests;
mod note_tests;
mod passkey_tests;
mod wire_tests;

mod tests {
    use bitwarden_auth::AuthClientExt;
    use bitwarden_core::Client;
    use bitwarden_crypto::Kdf;
    use bitwarden_vault::VaultClientExt;

    #[test]
    fn native_auth_and_vault_traits_are_available_for_the_sdk_client() {
        fn requires_exts<T: AuthClientExt + VaultClientExt>() {}
        requires_exts::<Client>();
        let defaults = Kdf::default_argon2();
        assert!(matches!(defaults, Kdf::Argon2id { .. }));
    }
}
