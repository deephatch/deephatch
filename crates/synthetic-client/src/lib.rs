//! Read-only development client for the disposable multi-item Vaultwarden
//! account. No public endpoint selector, persisted session or sample fallback.
#![cfg(feature = "live-synthetic-collection")]

use bitwarden_core::key_management::MasterPasswordAuthenticationData;
use deephatch_core::vault_browse::BrowseCollection;
use deephatch_fixture_prelogin::{
    sync::{FixtureSyncItemKind as Kind, SyncTransportError, fetch_multi_collection},
    token::TokenTransportError,
};
use zeroize::Zeroizing;

mod collection;
mod sdk;

/// Fixed diagnostics only. No SDK errors, identifiers, secrets or server data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MultiError {
    InvalidPasswordInput,
    InvalidCredentials,
    ExchangeFailed,
    UnexpectedCollection,
    DecryptionFailed,
}

/// Blocking. Run off the UI thread. The caller owns and clears the password
/// and must recheck the native session generation before publishing items.
pub fn unlock_multi(ca_pem: &[u8], password: &str) -> Result<BrowseCollection, MultiError> {
    if !(1..=1024).contains(&password.len()) || password.contains(['\0', '\r', '\n']) {
        return Err(MultiError::InvalidPasswordInput);
    }
    let (unlock, items) = fetch_multi_collection(ca_pem, |params, salt| {
        let kdf = sdk::sdk_kdf(params).map_err(|_| ())?;
        let auth =
            MasterPasswordAuthenticationData::derive(password, &kdf, salt).map_err(|_| ())?;
        let bytes = Zeroizing::new(auth.master_password_authentication_hash.into_bytes());
        Ok(Zeroizing::new(bytes.as_slice().try_into().map_err(|_| ())?))
    })
    .map_err(|error| match error {
        SyncTransportError::Token(TokenTransportError::InvalidFixtureCredentials) => {
            MultiError::InvalidCredentials
        }
        SyncTransportError::Rejected(_) => MultiError::UnexpectedCollection,
        _ => MultiError::ExchangeFailed,
    })?;
    require_fixture_kinds(items.iter().map(|item| item.kind()))?;
    collection::open_collection(&unlock, password, items).map_err(|_| MultiError::DecryptionFailed)
}

// Treat an incomplete seed as a failed unlock. The separate readback proof
// checks the full text against the manifest without embedding it in the app.
fn require_fixture_kinds(kinds: impl Iterator<Item = Kind>) -> Result<(), MultiError> {
    let mut counts = [0usize; 3];
    for kind in kinds {
        counts[match kind {
            Kind::SecureNote => 0,
            Kind::Card => 1,
            Kind::Identity => 2,
            _ => return Err(MultiError::UnexpectedCollection),
        }] += 1;
    }
    if counts != [3, 1, 1] {
        return Err(MultiError::UnexpectedCollection);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_input_and_untrusted_ca_fail_locally() {
        for password in ["", "bad\n", "bad\r", "bad\0", &"a".repeat(1025)] {
            assert_eq!(
                unlock_multi(&[], password).err(),
                Some(MultiError::InvalidPasswordInput)
            );
        }
        assert_eq!(
            unlock_multi(&[], "synthetic").err(),
            Some(MultiError::ExchangeFailed)
        );
    }

    #[test]
    fn incomplete_or_wrong_fixture_is_not_publishable() {
        use Kind::*;
        let dataset = [Card, SecureNote, Identity, SecureNote, SecureNote];
        assert!(require_fixture_kinds(dataset.into_iter()).is_ok());
        assert!(require_fixture_kinds(dataset[1..].iter().copied()).is_err());
        for other in [Login, Card, SshKey, Identity] {
            let mut changed = dataset;
            changed[4] = other;
            assert!(require_fixture_kinds(changed.into_iter()).is_err());
        }
    }
}
