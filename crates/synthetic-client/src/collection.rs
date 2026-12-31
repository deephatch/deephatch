//! Shared, all-or-nothing SDK projection for offline and live synthetic items.

use bitwarden_crypto::{EncString, KeyStore};
use deephatch_core::vault_browse::{
    BrowseCollection, BrowseInputError, BrowseItem, RecordKind, UnsupportedItemKind,
};
use deephatch_fixture_prelogin::sync::{FixtureSyncItem, FixtureSyncItemKind as Kind};
use deephatch_prelogin::fixture_login::FixtureUnlock;

use crate::sdk::{FixtureKeyIds, SdkError, decrypt_field, sdk_item_key, sdk_unlock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OpenError {
    Sdk(SdkError),
    Native(BrowseInputError),
}

pub(crate) fn open_collection(
    unlock: &FixtureUnlock,
    password: &str,
    projected: Vec<FixtureSyncItem>,
) -> Result<BrowseCollection, OpenError> {
    let sdk = sdk_unlock(unlock).map_err(OpenError::Sdk)?;
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = sdk
        .unwrap_to_context(password, &mut context)
        .map_err(|_| OpenError::Sdk(SdkError::Unlock))?;
    let items = projected
        .into_iter()
        .map(|item| {
            let key = sdk_item_key(&mut context, user_key, item.item_key())?;
            let mut decrypt = |value| {
                let encrypted = EncString::parse_strict(value).map_err(|_| SdkError::Envelope)?;
                decrypt_field(&mut context, key, &encrypted)
            };
            let title = decrypt(item.encrypted_title())?;
            let id = item.id().to_owned();
            let kind = match item.kind() {
                Kind::SecureNote => {
                    let encrypted_note = item.encrypted_note().ok_or(SdkError::Envelope)?;
                    let notes = decrypt(encrypted_note)?;
                    return Ok(BrowseItem::SecureNote { id, title, notes });
                }
                Kind::Login if item.encrypted_fields().next().is_none() => {
                    UnsupportedItemKind::Login
                }
                Kind::Login | Kind::Card | Kind::Identity => {
                    let kind = match item.kind() {
                        Kind::Login => RecordKind::SyncedLogin,
                        Kind::Card => RecordKind::Card,
                        _ => RecordKind::Identity,
                    };
                    let mut fields = Vec::new();
                    for (name, encrypted) in item.encrypted_fields() {
                        let value = decrypt(encrypted)?;
                        if kind == RecordKind::SyncedLogin || !value.is_empty() {
                            fields.push((name.to_owned(), value));
                        }
                    }
                    return Ok(BrowseItem::Record {
                        id,
                        title,
                        kind,
                        fields,
                    });
                }
                Kind::SshKey => UnsupportedItemKind::SshKey,
            };
            Ok(BrowseItem::Unsupported { id, title, kind })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(OpenError::Sdk)?;
    BrowseCollection::try_new(items).map_err(OpenError::Native)
}
