//! Offline proof only. This test target has no fixture transport entry point.

use deephatch_core::vault_browse::{BrowseCollection, BrowseInputError};
use deephatch_fixture_prelogin::sync::{SyncResponseError, decode_offline_fixture_collection};
use deephatch_prelogin::fixture_login::FixtureUnlock;

#[path = "../synthetic-client/src/collection.rs"]
mod collection;
#[path = "../../src-tauri/src/native_demo/reveal.rs"]
mod reveal;
#[path = "../synthetic-client/src/sdk.rs"]
mod sdk;
use sdk::SdkError;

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
    let projected = decode_offline_fixture_collection(body).map_err(CollectionError::Wire)?;
    collection::open_collection(unlock, password, projected).map_err(|err| match err {
        collection::OpenError::Sdk(err) => CollectionError::Sdk(err),
        collection::OpenError::Native(err) => CollectionError::Native(err),
    })
}

#[path = "offline_collection_tests.rs"]
mod tests;
