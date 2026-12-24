//! Shared Bitwarden SDK adapter for synthetic fixture probes and the opt-in client.

use std::num::NonZeroU32;

use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{Decryptable, EncString, Kdf, KeyStoreContext, key_slot_ids};
use deephatch_fixture_prelogin::token::KdfParameters;
use deephatch_prelogin::fixture_login::FixtureUnlock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SdkError {
    Kdf,
    Envelope,
    Unlock,
    Decryption,
}

key_slot_ids! {
    #[symmetric]
    pub(crate) enum FixtureSymmetric { #[local] Local(LocalId), }
    #[private]
    pub(crate) enum FixturePrivate { #[local] Local(LocalId), }
    #[signing]
    pub(crate) enum FixtureSigning { #[local] Local(LocalId), }
    pub(crate) FixtureKeyIds => FixtureSymmetric, FixturePrivate, FixtureSigning;
}

pub(crate) fn sdk_kdf(
    (algorithm, iterations, memory, parallelism): KdfParameters,
) -> Result<Kdf, SdkError> {
    let iterations = NonZeroU32::new(iterations).ok_or(SdkError::Kdf)?;
    match (algorithm, memory, parallelism) {
        (0, None, None) => Ok(Kdf::PBKDF2 { iterations }),
        (1, Some(memory), Some(parallelism)) => Ok(Kdf::Argon2id {
            iterations,
            memory: NonZeroU32::new(memory).ok_or(SdkError::Kdf)?,
            parallelism: NonZeroU32::new(parallelism).ok_or(SdkError::Kdf)?,
        }),
        _ => Err(SdkError::Kdf),
    }
}

pub(crate) fn sdk_unlock(unlock: &FixtureUnlock) -> Result<MasterPasswordUnlockData, SdkError> {
    let p = unlock.kdf().parameters();
    Ok(MasterPasswordUnlockData {
        kdf: sdk_kdf((p.algorithm, p.iterations, p.memory_mib, p.parallelism))?,
        salt: unlock.salt().to_owned(),
        master_key_wrapped_user_key: EncString::parse_strict(unlock.wrapped_user_key())
            .map_err(|_| SdkError::Envelope)?,
        contained_key_id: None,
    })
}

pub(crate) fn sdk_item_key(
    context: &mut KeyStoreContext<'_, FixtureKeyIds>,
    user_key: FixtureSymmetric,
    wrapped: Option<&str>,
) -> Result<FixtureSymmetric, SdkError> {
    match wrapped {
        Some(wrapped) => {
            let item = EncString::parse_strict(wrapped).map_err(|_| SdkError::Envelope)?;
            context
                .unwrap_symmetric_key(user_key, &item)
                .map_err(|_| SdkError::Unlock)
        }
        None => Ok(user_key),
    }
}

pub(crate) fn decrypt_field(
    context: &mut KeyStoreContext<'_, FixtureKeyIds>,
    key: FixtureSymmetric,
    encrypted: &EncString,
) -> Result<String, SdkError> {
    encrypted
        .decrypt(context, key)
        .map_err(|_| SdkError::Decryption)
}
