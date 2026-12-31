// No transport, environment, credentials, or live fixture.
use super::{
    Dataset, Kind, collection,
    fixture_data::{PASSWORD, fixture_with_details},
    require_fixture_kinds,
    reveal::{kind_name, selected},
};
use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_service::VaultService,
};
use deephatch_fixture_prelogin::sync::decode_offline_fixture_collection;
use serde_json::{Value, json};
use std::collections::BTreeMap;

struct NoClipboard;
impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        panic!("unexpected clipboard use")
    }
}

#[test]
fn encrypted_login_pair_is_read_only_and_never_joins_title_search() {
    let (unlock, wire) = fixture_with_details(&json!({"card":{}, "identity":{}}), true);
    let decode = |wire: &Value| {
        decode_offline_fixture_collection(&serde_json::to_vec(wire).unwrap()).unwrap()
    };
    let projected = decode(&wire);
    assert!(require_fixture_kinds(projected.iter().map(|v| v.kind()), Dataset::Base).is_err());
    assert!(require_fixture_kinds(projected.iter().map(|v| v.kind()), Dataset::WithLogins).is_ok());
    assert_eq!(
        projected.iter().filter(|v| v.kind() == Kind::Login).count(),
        2
    );
    let collection = collection::open_collection(&unlock, PASSWORD, projected).unwrap();
    let mut vault = VaultService::<(), _, ()>::new();
    let attempt = vault.begin_unlock().unwrap();
    assert!(vault.finish_unlock(attempt, Some(())));
    let permit = vault.permit().unwrap();
    assert!(vault.complete_sync(&permit, collection));
    let mut visible = BTreeMap::new();
    let search = vault.begin_title_search(&permit).unwrap();
    for needle in [
        "first-user",
        "second-user",
        "example.invalid",
        "first-secret",
        "second-secret",
    ] {
        vault
            .publish_title_search(&search, needle, 0, |page| assert!(page.matches.is_empty()))
            .unwrap();
    }
    vault
        .publish_title_search(&search, "duplicate login", 0, |page| {
            assert_eq!(page.matches.len(), 2);
            for item in page.matches {
                assert!(kind_name(item.kind) == "synced_login" && item.title == "Duplicate login");
                visible.insert(item.id.to_owned(), item.selection.clone());
            }
        })
        .unwrap();
    for (id, other, user, secret) in [
        ("one", "two", "first-user", "  first-secret  "),
        ("two", "one", "second-user", "second-secret"),
    ] {
        assert!(selected(&vault, &permit, &visible, Some(other), id).is_none());
        let result = selected(&vault, &permit, &visible, Some(id), id).unwrap();
        assert!(
            result
                == json!({"id":id,"kind":"synced_login","title":"Duplicate login","note":"",
            "fields":[{"label":"Website","value":"https://example.invalid/site"},{"label":"Username","value":user},{"label":"Password","value":secret}]})
        );
    }
    vault.lock(&mut NoClipboard);
    assert!(selected(&vault, &permit, &visible, Some("one"), "one").is_none());
    let mut restricted = wire.clone();
    restricted["ciphers"][5]["viewPassword"] = json!(false);
    assert_eq!(decode(&restricted)[5].encrypted_fields().count(), 0);
    let mut bad = wire.clone();
    bad["ciphers"][5]["login"]["password"] = wire["ciphers"][6]["login"]["password"].clone();
    assert!(collection::open_collection(&unlock, PASSWORD, decode(&bad)).is_err());
}
