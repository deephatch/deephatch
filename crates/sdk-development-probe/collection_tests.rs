use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{EncString, KeyStore, PrimitiveEncryptable};
use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_browse::{
        BrowseCollection, BrowseDetail, BrowseError, BrowseInputError, BrowseItemKind,
        BrowseSelection, TitleSearchError, TitleSearchRequest,
    },
    vault_service::VaultService,
};
use deephatch_prelogin::decode_password_prelogin;
use serde_json::Value;

use crate::adapter::{AdapterError, EncryptedSyntheticNote, ProbeKeyIds, VerifiedPrelogin};

const PASSWORD: &str = "synthetic-offline-collection-password";
const PRELOGIN: &[u8] = br#"{"salt":"offline-collection@example.test","kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}}"#;
const DATASET: &str = include_str!("../../dev/vaultwarden/synthetic-dataset.json");

type Vault = VaultService<(), BrowseCollection, ()>;

struct NoClipboard;

impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        panic!("browsing must never create clipboard ownership");
    }
}

struct Note<'a> {
    id: &'a str,
    title: &'a str,
    notes: &'a str,
}

fn secure_notes(dataset: &Value) -> Vec<Note<'_>> {
    dataset
        .as_array()
        .expect("synthetic dataset array")
        .iter()
        .filter(|item| item["kind"].as_str() == Some("secure_note"))
        .map(|item| Note {
            id: item["id"].as_str().expect("synthetic item id"),
            title: item["title"].as_str().expect("synthetic item title"),
            notes: item["notes"].as_str().expect("synthetic item body"),
        })
        .collect()
}

fn encrypt_notes(
    notes: &[Note<'_>],
) -> (
    VerifiedPrelogin,
    MasterPasswordUnlockData,
    Vec<EncryptedSyntheticNote>,
    EncString,
) {
    let prelogin = decode_password_prelogin(PRELOGIN).expect("valid synthetic prelogin");
    let verified = VerifiedPrelogin::from_validated(&prelogin).expect("synthetic SDK prelogin");
    let store: KeyStore<ProbeKeyIds> = KeyStore::default();
    let mut context = store.context();
    let key = context.generate_symmetric_key();
    let unlock =
        MasterPasswordUnlockData::derive(PASSWORD, verified.kdf(), verified.salt(), key, &context)
            .unwrap_or_else(|_| panic!("SDK failed to wrap the synthetic user key"));
    let encrypted = notes
        .iter()
        .map(|note| EncryptedSyntheticNote {
            id: note.id.into(),
            title: note
                .title
                .encrypt(&mut context, key)
                .unwrap_or_else(|_| panic!("SDK failed to encrypt a synthetic title")),
            notes: note
                .notes
                .encrypt(&mut context, key)
                .unwrap_or_else(|_| panic!("SDK failed to encrypt a synthetic body")),
        })
        .collect();
    let other_key = context.generate_symmetric_key();
    let unreadable = "synthetic note with a different key"
        .encrypt(&mut context, other_key)
        .unwrap_or_else(|_| panic!("SDK failed to encrypt the synthetic rejection input"));
    (verified, unlock, encrypted, unreadable)
}

fn select_matches(
    vault: &Vault,
    request: &TitleSearchRequest,
    query: &str,
    expected_ids: &[&str],
) -> Vec<BrowseSelection> {
    let mut selections = None;
    vault
        .publish_title_search(request, query, 0, |results| {
            assert!(!results.has_more);
            assert_eq!(results.matches.len(), expected_ids.len());
            selections = Some(
                results
                    .matches
                    .iter()
                    .zip(expected_ids)
                    .map(|(summary, id)| {
                        assert!(summary.id == *id, "unexpected search result identity");
                        assert_eq!(summary.kind, BrowseItemKind::SecureNote);
                        summary.selection.clone()
                    })
                    .collect(),
            );
        })
        .expect("publish native title search");
    selections.expect("native title search callback ran")
}

#[test]
fn sdk_collection_search_reads_duplicate_and_unicode_notes_then_denies_locked_access() {
    let dataset =
        serde_json::from_str(DATASET).unwrap_or_else(|_| panic!("invalid synthetic dataset"));
    let expected = secure_notes(&dataset);
    let (prelogin, unlock, encrypted, _) = encrypt_notes(&expected);
    let mut vault = Vault::new();
    let attempt = vault.begin_unlock().expect("start synthetic unlock");
    assert!(vault.permit().is_none());
    let collection = prelogin
        .open_synthetic_collection(&unlock, PASSWORD, &encrypted)
        .expect("SDK opens synthetic collection");
    assert!(vault.finish_unlock(attempt, Some(())));
    let permit = vault.permit().expect("obtain unlocked vault permit");
    assert!(matches!(
        vault.begin_title_search(&permit),
        Err(TitleSearchError::CollectionUnavailable)
    ));
    assert!(vault.complete_sync(&permit, collection));
    let request = vault
        .begin_title_search(&permit)
        .expect("bind title search");
    assert!(select_matches(&vault, &request, "Mañana", &[]).is_empty());

    let mut previous_selection = None;
    for (query, expected_ids) in [
        (
            "  SHARED TITLE  ",
            ["synthetic-note-north", "synthetic-note-south"].as_slice(),
        ),
        (" CAFÉ 東京 🐣 ", ["synthetic-note-unicode"].as_slice()),
    ] {
        for (selection, id) in select_matches(&vault, &request, query, expected_ids)
            .into_iter()
            .zip(expected_ids)
        {
            let note = expected
                .iter()
                .find(|note| note.id == *id)
                .expect("fixture note exists");
            let mut delivered = false;
            vault
                .publish_browse_detail(&permit, &selection, |detail| {
                    let BrowseDetail::SecureNote { id, title, notes } = detail else {
                        panic!("expected Secure Note detail");
                    };
                    assert!(id == note.id, "unexpected detail identity");
                    assert!(title == note.title, "unexpected detail title");
                    assert!(notes == note.notes, "unexpected detail body");
                    delivered = true;
                })
                .expect("publish native note detail");
            assert!(delivered);
            previous_selection = Some(selection);
        }
    }

    let selection = previous_selection.expect("at least one native search selection");
    vault.lock(&mut NoClipboard);
    assert!(vault.permit().is_none());
    assert_eq!(
        vault.publish_browse_summaries(&permit, |_| panic!("locked vault published summaries")),
        Err(BrowseError::StaleSession),
    );
    assert_eq!(
        vault.publish_title_search(&request, "title", 0, |_| panic!(
            "locked vault published search results"
        )),
        Err(TitleSearchError::StaleSession),
    );
    assert_eq!(
        vault.publish_browse_detail(&permit, &selection, |_| panic!(
            "locked vault published detail"
        )),
        Err(BrowseError::StaleSession),
    );
}

#[test]
fn failed_sdk_collection_never_completes_unlock() {
    let dataset =
        serde_json::from_str(DATASET).unwrap_or_else(|_| panic!("invalid synthetic dataset"));
    let expected = secure_notes(&dataset);
    let (prelogin, unlock, mut encrypted, unreadable) = encrypt_notes(&expected);
    let mut vault = Vault::new();

    let attempt = vault.begin_unlock().expect("start synthetic unlock");
    let result =
        prelogin.open_synthetic_collection(&unlock, "wrong synthetic password", &encrypted);
    assert!(matches!(result, Err(AdapterError::UnlockFailed)));
    assert!(!vault.finish_unlock(attempt, result.ok().map(|_| ())));
    assert!(vault.permit().is_none());

    let attempt = vault.begin_unlock().expect("start synthetic unlock");
    let duplicate = encrypted[0].id.clone();
    let last = encrypted.last_mut().expect("fixture contains notes");
    let original_id = std::mem::replace(&mut last.id, duplicate);
    let result = prelogin.open_synthetic_collection(&unlock, PASSWORD, &encrypted);
    assert!(matches!(
        result,
        Err(AdapterError::CollectionRejected(
            BrowseInputError::DuplicateItemId
        ))
    ));
    assert!(!vault.finish_unlock(attempt, result.ok().map(|_| ())));
    assert!(vault.permit().is_none());

    let attempt = vault.begin_unlock().expect("start synthetic unlock");
    let last = encrypted.last_mut().expect("fixture contains notes");
    last.id = original_id;
    last.notes = unreadable;
    let result = prelogin.open_synthetic_collection(&unlock, PASSWORD, &encrypted);
    assert!(matches!(result, Err(AdapterError::NoteReadFailed)));
    assert!(!vault.finish_unlock(attempt, result.ok().map(|_| ())));
    assert!(vault.permit().is_none());
}
