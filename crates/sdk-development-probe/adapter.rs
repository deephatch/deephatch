//! Offline qualification only. Not linked by the DeepHatch application.

use std::num::NonZeroU32;

use bitwarden_auth::login::login_via_password::PasswordPreloginResponse;
use bitwarden_core::key_management::{MasterPasswordAuthenticationData, MasterPasswordUnlockData};
use bitwarden_crypto::{Decryptable, EncString, Kdf, KeyStore, KeyStoreContext, key_slot_ids};
use deephatch_core::vault_browse::{BrowseCollection, BrowseInputError, BrowseItem};
use deephatch_prelogin::{
    PasswordPrelogin, SaltSource,
    fixture_login::{LoginResponseError, PASSWORD_TOKEN_URL, decode_fixture_login},
    vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AdapterError {
    InvalidValidatedParameters,
    WireRejected(LoginResponseError),
    InvalidWrappedKey,
    AuthenticationUnlockMismatch,
    DerivationFailed,
    UnlockFailed,
    NoteReadFailed,
    CollectionRejected(BrowseInputError),
}

key_slot_ids! {
    #[symmetric]
    pub(crate) enum ProbeSymmetric { #[local] Local(LocalId), }
    #[private]
    pub(crate) enum ProbePrivate { #[local] Local(LocalId), }
    #[signing]
    pub(crate) enum ProbeSigning { #[local] Local(LocalId), }
    pub(crate) ProbeKeyIds => ProbeSymmetric, ProbePrivate, ProbeSigning;
}

/// Offline test session holding one synthetic plaintext string, not vault
/// state. It is dropped normally; no zeroization guarantee is tested here.
pub(crate) struct OfflineNoteSession(String);

impl OfflineNoteSession {
    pub(crate) fn matches_synthetic_note(&self, expected: &str) -> bool {
        self.0 == expected
    }
}

/// The public synthetic fixture ID travels alongside the SDK-encrypted fields.
pub(crate) struct EncryptedSyntheticNote {
    pub(crate) id: String,
    pub(crate) title: EncString,
    pub(crate) notes: EncString,
}

/// Keep the SDK's Debug/Serialize prelogin type private to this proof. Only
/// decoder-validated input may enter, and no SDK error payload is retained.
pub(crate) struct VerifiedPrelogin {
    prelogin: PasswordPreloginResponse,
    salt_source: SaltSource,
}

impl VerifiedPrelogin {
    pub(crate) fn from_validated(input: &PasswordPrelogin) -> Result<Self, AdapterError> {
        let p = input.kdf().parameters();
        let invalid = AdapterError::InvalidValidatedParameters;
        let iterations = NonZeroU32::new(p.iterations).ok_or(invalid)?;
        let kdf = match (p.algorithm, p.memory_mib, p.parallelism) {
            (0, None, None) => Kdf::PBKDF2 { iterations },
            (1, Some(memory), Some(parallelism)) => Kdf::Argon2id {
                iterations,
                memory: NonZeroU32::new(memory).ok_or(invalid)?,
                parallelism: NonZeroU32::new(parallelism).ok_or(invalid)?,
            },
            _ => return Err(invalid),
        };
        Ok(Self {
            prelogin: PasswordPreloginResponse {
                kdf,
                salt: input.salt().to_owned(),
            },
            salt_source: input.salt_source(),
        })
    }

    pub(crate) fn kdf(&self) -> &Kdf {
        &self.prelogin.kdf
    }

    pub(crate) fn salt(&self) -> &str {
        &self.prelogin.salt
    }

    /// The pinned SDK normalizes the salt inside its derivation. Equality here
    /// is on the raw validated values, not a claim about KDF input bytes.
    pub(crate) fn derive_if_unlock_matches(
        &self,
        independently_validated_unlock: &Self,
        synthetic_password: &str,
    ) -> Result<MasterPasswordAuthenticationData, AdapterError> {
        if self.salt_source != independently_validated_unlock.salt_source
            || self.salt() != independently_validated_unlock.salt()
            || self.kdf() != independently_validated_unlock.kdf()
        {
            return Err(AdapterError::AuthenticationUnlockMismatch);
        }
        MasterPasswordAuthenticationData::derive(synthetic_password, self.kdf(), self.salt())
            .map_err(|_| AdapterError::DerivationFailed)
    }

    /// This fixture builds its own SDK unlock record. It does not parse or
    /// trust a login response. A production unlock decoder is a separate gate.
    pub(crate) fn open_synthetic_note(
        &self,
        unlock: &MasterPasswordUnlockData,
        synthetic_password: &str,
        encrypted_note: &EncString,
    ) -> Result<OfflineNoteSession, AdapterError> {
        let store: KeyStore<ProbeKeyIds> = KeyStore::default();
        let mut context = store.context();
        let key = self.unwrap_user_key(unlock, synthetic_password, &mut context)?;
        encrypted_note
            .decrypt(&mut context, key)
            .map(OfflineNoteSession)
            .map_err(|_| AdapterError::NoteReadFailed)
    }

    /// Build the complete native snapshot with one SDK unwrap. A failed field
    /// decryption or invalid collection returns no items to the native owner.
    pub(crate) fn open_synthetic_collection(
        &self,
        unlock: &MasterPasswordUnlockData,
        synthetic_password: &str,
        encrypted_notes: &[EncryptedSyntheticNote],
    ) -> Result<BrowseCollection, AdapterError> {
        let store: KeyStore<ProbeKeyIds> = KeyStore::default();
        let mut context = store.context();
        let key = self.unwrap_user_key(unlock, synthetic_password, &mut context)?;
        let items = encrypted_notes
            .iter()
            .map(|note| {
                let title = note
                    .title
                    .decrypt(&mut context, key)
                    .map_err(|_| AdapterError::NoteReadFailed)?;
                let notes = note
                    .notes
                    .decrypt(&mut context, key)
                    .map_err(|_| AdapterError::NoteReadFailed)?;
                Ok(BrowseItem::SecureNote {
                    id: note.id.clone(),
                    title,
                    notes,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        BrowseCollection::try_new(items).map_err(AdapterError::CollectionRejected)
    }

    fn unwrap_user_key(
        &self,
        unlock: &MasterPasswordUnlockData,
        synthetic_password: &str,
        context: &mut KeyStoreContext<'_, ProbeKeyIds>,
    ) -> Result<ProbeSymmetric, AdapterError> {
        if &unlock.kdf != self.kdf() || unlock.salt != self.salt() {
            return Err(AdapterError::AuthenticationUnlockMismatch);
        }
        unlock
            .unwrap_to_context(synthetic_password, context)
            .map_err(|_| AdapterError::UnlockFailed)
    }
}

/// Test-only handoff. Only the decoder's accepted unlock values may enter the
/// pinned SDK's strict parsing boundary. No token, grant, or request is used.
pub(crate) fn open_wire_note(
    input: &PasswordPrelogin,
    body: &[u8],
    synthetic_password: &str,
    encrypted_note: &EncString,
) -> Result<OfflineNoteSession, AdapterError> {
    let decoded = decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, input, body)
        .map_err(AdapterError::WireRejected)?;
    let prelogin = VerifiedPrelogin::from_validated(input)?;
    let unlock = MasterPasswordUnlockData {
        // The decoder has independently validated and matched the nested KDF.
        kdf: prelogin.kdf().clone(),
        master_key_wrapped_user_key: EncString::parse_strict(decoded.wrapped_user_key())
            .map_err(|_| AdapterError::InvalidWrappedKey)?,
        salt: decoded.salt().to_owned(),
        // Vaultwarden 1.37.5 has no contained-key identifier in this shape.
        contained_key_id: None,
    };
    prelogin.open_synthetic_note(&unlock, synthetic_password, encrypted_note)
}
