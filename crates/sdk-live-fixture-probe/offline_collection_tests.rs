use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{EncString, KeyStore, PrimitiveEncryptable};
use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_browse::{
        BrowseCollection, BrowseDetail, BrowseError, BrowseItemKind, RecordKind, TitleSearchError,
    },
    vault_service::VaultService,
};
use deephatch_fixture_prelogin::sync::SyncResponseError;
use deephatch_prelogin::{
    fixture_login::{FixtureUnlock, PASSWORD_TOKEN_URL, decode_fixture_login},
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};
use serde_json::{Value, json};

use super::{CollectionError, open_offline_fixture_collection};
use crate::sdk::{FixtureKeyIds, SdkError, sdk_kdf};

const DATASET: &str = include_str!("../../dev/vaultwarden/synthetic-dataset.json");
const PASSWORD: &str = "offline-collection-passphrase-never-registered";
const ITERATIONS: u32 = 615_000;

type Vault = VaultService<(), BrowseCollection, ()>;

struct NoClipboard;

impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        panic!("browsing never establishes clipboard ownership");
    }
}

fn fixture() -> (FixtureUnlock, Value) {
    fixture_with_details(
        &serde_json::from_str(include_str!("../../dev/vaultwarden/demo-details.json")).unwrap(),
    )
}

fn fixture_with_details(data: &Value) -> (FixtureUnlock, Value) {
    let dataset: Vec<Value> =
        serde_json::from_str(DATASET).unwrap_or_else(|_| panic!("invalid synthetic dataset"));
    let prelogin = decode_fixture_prelogin(
        PASSWORD_PRELOGIN_URL,
        ROUNDTRIP_ACCOUNT,
        br#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#,
    )
    .expect("synthetic prelogin");
    let kdf = sdk_kdf((0, ITERATIONS, None, None)).expect("fixture KDF");
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = context.generate_symmetric_key();
    let unlock =
        MasterPasswordUnlockData::derive(PASSWORD, &kdf, ROUNDTRIP_ACCOUNT, user_key, &context)
            .expect("SDK fixture unlock");
    let wrapped = unlock.master_key_wrapped_user_key.to_string();
    let token = json!({
        "access_token": "offline-placeholder",
        "refresh_token": "offline-placeholder",
        "expires_in": 7199,
        "token_type": "Bearer",
        "scope": "api offline_access",
        "ForcePasswordReset": false,
        "MasterPasswordPolicy": {"Object": "masterPasswordPolicy"},
        "UserDecryptionOptions": {
            "HasMasterPassword": true,
            "Object": "userDecryptionOptions",
            "MasterPasswordUnlock": {
                "Kdf": {"KdfType": 0, "Iterations": ITERATIONS, "Memory": null, "Parallelism": null},
                "Salt": ROUNDTRIP_ACCOUNT,
                "MasterKeyWrappedUserKey": wrapped
            }
        }
    });
    let unlock = decode_fixture_login(
        PASSWORD_TOKEN_URL,
        ROUNDTRIP_ACCOUNT,
        &prelogin,
        &serde_json::to_vec(&token).unwrap(),
    )
    .expect("valid fixture response");
    let ciphers: Vec<_> = dataset
        .iter()
        .enumerate()
        .map(|(position, item)| {
            let (key, item_key) = if position % 2 == 0 {
                let key = context.generate_symmetric_key();
                let wrapped = context.wrap_symmetric_key(user_key, key).expect("item key");
                (key, Some(wrapped.to_string()))
            } else {
                (user_key, None)
            };
            let title: EncString = item["title"]
                .as_str()
                .unwrap()
                .encrypt(&mut context, key)
                .unwrap_or_else(|_| panic!("SDK failed to encrypt the fixture title"));
            let mut cipher = json!({
                "object": "cipherDetails", "id": item["id"], "name": title.to_string(),
                "organizationId": null, "folderId": null, "deletedDate": null,
                "reprompt": 0, "key": item_key, "attachments": null, "collectionIds": []
            });
            match item["kind"].as_str().unwrap() {
                "secure_note" => {
                    let notes: EncString = item["notes"]
                        .as_str()
                        .unwrap()
                        .encrypt(&mut context, key)
                        .unwrap_or_else(|_| panic!("SDK failed to encrypt the fixture note body"));
                    cipher["type"] = json!(2);
                    cipher["notes"] = json!(notes.to_string());
                    cipher["secureNote"] = json!({"type": 0});
                }
                name @ ("card" | "identity") => {
                    cipher["type"] = json!(if name == "card" { 3 } else { 4 });
                    cipher[name] = json!({});
                    for (field, value) in data[name].as_object().unwrap() {
                        if value.is_null() {
                            cipher[name][field] = Value::Null;
                            continue;
                        }
                        let encrypted: EncString = value
                            .as_str()
                            .unwrap()
                            .encrypt(&mut context, key)
                            .expect("encrypt field");
                        cipher[name][field] = json!(encrypted.to_string());
                    }
                }
                _ => panic!("unsupported synthetic dataset kind"),
            }
            cipher
        })
        .collect();
    let body = json!({
        "object": "sync",
        "profile": {"object": "profile", "email": ROUNDTRIP_ACCOUNT, "organizations": []},
        "folders": [], "collections": [], "policies": [], "policiesNew": [],
        "domains": null, "sends": [], "userDecryption": {"masterPasswordUnlock": null},
        "ciphers": ciphers
    });
    (unlock, body)
}

#[test]
fn fixture_collection_browses_searches_and_locks() {
    let (unlock, wire) = fixture();
    let mut vault = Vault::new();
    let attempt = vault.begin_unlock().unwrap();
    let collection =
        open_offline_fixture_collection(&unlock, PASSWORD, &serde_json::to_vec(&wire).unwrap())
            .expect("complete SDK collection");
    assert!(vault.finish_unlock(attempt, Some(())));
    let permit = vault.permit().unwrap();
    assert!(vault.complete_sync(&permit, collection));
    vault
        .publish_browse_summaries(&permit, |items| {
            assert_eq!(items.len(), 5);
            assert!(items[0].id == "synthetic-card", "unexpected first item ID");
            assert_eq!(items[0].kind, BrowseItemKind::Record(RecordKind::Card));
            assert!(
                items[1].id == "synthetic-identity",
                "unexpected second item ID"
            );
            assert_eq!(items[1].kind, BrowseItemKind::Record(RecordKind::Identity));
        })
        .unwrap();

    let search = vault.begin_title_search(&permit).unwrap();
    let dataset: Vec<Value> =
        serde_json::from_str(DATASET).unwrap_or_else(|_| panic!("invalid synthetic dataset"));
    let mut last_selection = None;
    for (query, ids) in [
        (
            " shared title ",
            &["synthetic-note-north", "synthetic-note-south"][..],
        ),
        (" CAFÉ 東京 🐣 ", &["synthetic-note-unicode"][..]),
        ("sample", &["synthetic-card", "synthetic-identity"][..]),
        ("Mañana", &[][..]),
    ] {
        let mut selected = Vec::new();
        vault
            .publish_title_search(&search, query, 0, |results| {
                assert!(!results.has_more);
                assert!(
                    results
                        .matches
                        .iter()
                        .map(|item| item.id)
                        .eq(ids.iter().copied()),
                    "unexpected title search results"
                );
                selected.extend(results.matches.iter().map(|item| item.selection.clone()));
            })
            .unwrap();
        for (selection, expected_id) in selected.into_iter().zip(ids) {
            let expected = dataset
                .iter()
                .find(|item| item["id"] == *expected_id)
                .unwrap();
            vault
                .publish_browse_detail(&permit, &selection, |detail| match detail {
                    BrowseDetail::SecureNote { id, title, notes } => {
                        assert!(expected["kind"] == "secure_note", "unexpected detail kind");
                        assert!(expected["id"] == id, "unexpected detail ID");
                        assert!(expected["title"] == title, "unexpected note title");
                        assert!(expected["notes"] == notes, "unexpected note body");
                    }
                    BrowseDetail::Unsupported { .. } => panic!("unexpected kind"),
                    BrowseDetail::Record {
                        id,
                        title,
                        kind,
                        fields,
                    } => {
                        let data: Value = serde_json::from_str(include_str!(
                            "../../dev/vaultwarden/demo-details.json"
                        ))
                        .unwrap();
                        let source = &data[expected["kind"].as_str().unwrap()];
                        assert_eq!(fields.len(), source.as_object().unwrap().len());
                        assert!(fields.iter().all(|(name, value)| source[name] == *value));
                        assert!(expected["id"] == id, "unexpected detail ID");
                        assert!(expected["title"] == title, "unexpected item title");
                        assert!(matches!(
                            (expected["kind"].as_str(), kind),
                            (Some("card"), RecordKind::Card)
                                | (Some("identity"), RecordKind::Identity)
                        ));
                    }
                })
                .unwrap();
            last_selection = Some(selection);
        }
    }
    let selection = last_selection.unwrap();
    vault.lock(&mut NoClipboard);
    assert!(vault.permit().is_none());
    assert_eq!(
        vault.publish_browse_summaries(&permit, |_| panic!("locked list")),
        Err(BrowseError::StaleSession)
    );
    assert_eq!(
        vault.publish_title_search(&search, "sample", 0, |_| panic!("locked search")),
        Err(TitleSearchError::StaleSession)
    );
    assert_eq!(
        vault.publish_browse_detail(&permit, &selection, |_| panic!("locked detail")),
        Err(BrowseError::StaleSession)
    );
}

#[test]
fn a_bad_field_or_user_key_prevents_collection_publication() {
    let (unlock, wire) = fixture();
    let mut duplicate = wire.clone();
    duplicate["ciphers"][4]["id"] = wire["ciphers"][0]["id"].clone();
    let mut wrong_key = wire.clone();
    wrong_key["ciphers"][4]["key"] = wire["ciphers"][2]["key"].clone();
    let mut invalid_key = wire.clone();
    invalid_key["ciphers"][4]["key"] = wire["ciphers"][2]["notes"].clone();
    let mut unverified_note = wire.clone();
    unverified_note["ciphers"][3]["notes"] = wire["ciphers"][2]["notes"].clone();
    let mut bad_card = wire.clone();
    bad_card["ciphers"][1]["card"]["number"] = wire["ciphers"][4]["name"].clone();
    let mut bad_identity = wire.clone();
    bad_identity["ciphers"][4]["identity"]["email"] = wire["ciphers"][1]["name"].clone();
    for (wire, password, error) in [
        (
            bad_card,
            PASSWORD,
            CollectionError::Sdk(SdkError::Decryption),
        ),
        (
            bad_identity,
            PASSWORD,
            CollectionError::Sdk(SdkError::Decryption),
        ),
        (
            duplicate,
            PASSWORD,
            CollectionError::Wire(SyncResponseError::DuplicateItemId),
        ),
        (
            wrong_key,
            PASSWORD,
            CollectionError::Sdk(SdkError::Decryption),
        ),
        (
            invalid_key,
            PASSWORD,
            CollectionError::Sdk(SdkError::Unlock),
        ),
        (
            unverified_note,
            PASSWORD,
            CollectionError::Sdk(SdkError::Decryption),
        ),
        (
            wire,
            "wrong offline password",
            CollectionError::Sdk(SdkError::Unlock),
        ),
    ] {
        let mut vault = Vault::new();
        let attempt = vault.begin_unlock().unwrap();
        let result =
            open_offline_fixture_collection(&unlock, password, &serde_json::to_vec(&wire).unwrap());
        assert!(
            matches!(result, Err(actual) if actual == error),
            "expected {error:?}"
        );
        assert!(!vault.finish_unlock(attempt, result.ok().map(|_| ())));
        assert!(vault.permit().is_none());
    }
}

// Independent of the sample renderer values. Exercise the user key for Card
// and the wrapped per-item key for Identity, in the decoder's display order.
const CARD: &[(&str, &str, &str)] = &[
    ("cardholderName", "Cardholder", "Sky Proof"),
    ("brand", "Brand", "Test Network"),
    ("number", "Number", "9876000000000000"),
    ("expMonth", "Expiration month", "09"),
    ("expYear", "Expiration year", "2098"),
    ("code", "Security code", "007"),
];
const IDENTITY: &[(&str, &str, &str)] = &[
    ("firstName", "First name", "Zoë"),
    ("lastName", "Last name", "Fixture"),
    ("email", "Email", "proof@example.invalid"),
    ("phone", "Phone", "555-0199"),
    ("company", "Company", "Test Co"),
    ("address1", "Address", "37 Example Street"),
    ("city", "City", "North Test"),
    ("state", "State", "ZZ"),
    ("postalCode", "Postal code", "00120"),
    ("country", "Country", "XX"),
];

#[test]
fn encrypted_records_reach_native_reveal_without_sample_fallback() {
    let mut data = json!({});
    for (kind, fields) in [("card", CARD), ("identity", IDENTITY)] {
        for &(key, _, value) in fields {
            data[kind][key] = json!(value);
        }
    }
    check_native_fields(&data, CARD, IDENTITY);
}

#[test]
fn missing_null_and_encrypted_empty_details_remain_absent() {
    let data = json!({
        "card": {"number": "", "brand": null},
        "identity": {"email": "", "company": null}
    });
    check_native_fields(&data, &[], &[]);
}

fn check_native_fields(data: &Value, card: &[(&str, &str, &str)], identity: &[(&str, &str, &str)]) {
    use crate::reveal::selected;
    let (unlock, wire) = fixture_with_details(data);
    let collection =
        open_offline_fixture_collection(&unlock, PASSWORD, &serde_json::to_vec(&wire).unwrap())
            .expect("authenticated records");
    let mut vault = Vault::new();
    let attempt = vault.begin_unlock().unwrap();
    assert!(vault.finish_unlock(attempt, Some(())));
    let permit = vault.permit().unwrap();
    assert!(vault.complete_sync(&permit, collection));
    let mut visible = std::collections::BTreeMap::new();
    let search = vault.begin_title_search(&permit).unwrap();
    for needle in ["9876000000000000", "proof@example.invalid"] {
        vault
            .publish_title_search(&search, needle, 0, |page| {
                assert!(page.matches.is_empty());
            })
            .unwrap();
    }
    vault
        .publish_title_search(&search, "sample", 0, |page| {
            assert_eq!(page.matches.len(), 2);
            for item in page.matches {
                visible.insert(item.id.to_owned(), item.selection.clone());
            }
        })
        .unwrap();
    for (kind, fields, other) in [
        ("card", card, "synthetic-identity"),
        ("identity", identity, "synthetic-card"),
    ] {
        let id = format!("synthetic-{kind}");
        assert!(selected(&vault, &permit, &visible, None, &id).is_none());
        assert!(selected(&vault, &permit, &visible, Some(other), &id).is_none());
        let result = selected(&vault, &permit, &visible, Some(&id), &id).unwrap();
        let expected: Vec<_> = fields
            .iter()
            .map(|(_, label, value)| json!({"label":label, "value":value}))
            .collect();
        assert!(
            result
                == json!({
                    "id":id, "title":format!("Sample {kind}"), "kind":kind,
                    "note":"", "fields":expected,
                }),
            "unexpected native record projection"
        );
    }
    vault.lock(&mut NoClipboard);
    for id in visible.keys() {
        assert!(selected(&vault, &permit, &visible, Some(id), id).is_none());
    }
}
