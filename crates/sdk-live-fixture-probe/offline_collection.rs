//! Offline proof only. This test target has no fixture transport entry point.

use bitwarden_crypto::{EncString, KeyStore};
use deephatch_core::vault_browse::{
    BrowseCollection, BrowseInputError, BrowseItem, UnsupportedItemKind,
};
use deephatch_fixture_prelogin::sync::{
    FixtureSyncItemKind, SyncResponseError, decode_offline_fixture_collection,
};
use deephatch_prelogin::fixture_login::FixtureUnlock;

mod sdk;
use sdk::{FixtureKeyIds, SdkError, decrypt_field, sdk_item_key, sdk_unlock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CollectionError {
    Wire(SyncResponseError),
    Sdk(SdkError),
    Native(BrowseInputError),
}

fn open_offline_fixture_collection(
    unlock: &FixtureUnlock,
    password: &str,
    body: &[u8],
) -> Result<BrowseCollection, CollectionError> {
    use FixtureSyncItemKind as Kind;
    let projected = decode_offline_fixture_collection(body).map_err(CollectionError::Wire)?;
    let sdk = sdk_unlock(unlock).map_err(CollectionError::Sdk)?;
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = sdk
        .unwrap_to_context(password, &mut context)
        .map_err(|_| CollectionError::Sdk(SdkError::Unlock))?;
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
                Kind::Login => UnsupportedItemKind::Login,
                Kind::Card => UnsupportedItemKind::Card,
                Kind::Identity => UnsupportedItemKind::Identity,
                Kind::SshKey => UnsupportedItemKind::SshKey,
            };
            Ok(BrowseItem::Unsupported { id, title, kind })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(CollectionError::Sdk)?;
    BrowseCollection::try_new(items).map_err(CollectionError::Native)
}

#[path = "offline_collection_tests.rs"]
mod tests;
