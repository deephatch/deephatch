use serde_json::{Value, json};

use super::{envelope, note_cipher, sync_body};
use crate::sync::{
    FixtureSyncItemKind, MAX_SYNC_ITEMS, MAX_SYNC_RESPONSE_BYTES, SyncResponseError as Error,
    decode_offline_fixture_collection,
};
use deephatch_prelogin::vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT;

fn cipher(id: &str) -> Value {
    let mut cipher: Value = serde_json::from_str(&note_cipher(&envelope(), None)).unwrap();
    cipher["id"] = json!(id);
    cipher["name"] = json!(envelope());
    cipher
}

fn body(ciphers: &[Value]) -> Vec<u8> {
    let mut wire: Value = serde_json::from_str(&sync_body(ROUNDTRIP_ACCOUNT, "")).unwrap();
    wire["ciphers"] = json!(ciphers);
    serde_json::to_vec(&wire).unwrap()
}

#[test]
fn projects_stable_ids_and_only_supported_details() {
    let mut card = cipher("card-generated-2");
    card["type"] = json!(3);
    card["notes"] = json!("ignored");
    card["card"] = json!({"number": envelope(), "unknown":"ignored"});
    card.as_object_mut().unwrap().remove("secureNote");
    let mut note = cipher("note-generated-1");
    note["key"] = json!(envelope());
    let items = decode_offline_fixture_collection(&body(&[card, note])).unwrap();
    assert_eq!(items[0].id(), "card-generated-2");
    assert_eq!(
        items[0].encrypted_fields().collect::<Vec<_>>(),
        [("number", envelope().as_str())]
    );
    assert_eq!(items[0].kind(), FixtureSyncItemKind::Card);
    assert_eq!(items[0].encrypted_title(), envelope());
    assert!(items[0].encrypted_note().is_none());
    assert_eq!(items[1].id(), "note-generated-1");
    assert_eq!(items[1].kind(), FixtureSyncItemKind::SecureNote);
    assert_eq!(items[1].encrypted_note(), Some(envelope().as_str()));
    assert_eq!(items[1].item_key(), Some(envelope().as_str()));
}

#[test]
fn checks_every_item_and_rejects_duplicates_and_unknown_kinds() {
    let good = cipher("good-item");
    for (field, value, expected) in [
        ("id", json!("good-item"), Error::DuplicateItemId),
        ("id", json!("invalid id"), Error::InvalidItemId),
        ("id", json!("a".repeat(129)), Error::InvalidItemId),
        ("type", json!(99), Error::UnsupportedState),
        ("object", json!("item"), Error::UnsupportedState),
        ("organizationId", json!("other"), Error::UnsupportedState),
        ("folderId", json!("other"), Error::UnsupportedState),
        ("archivedDate", json!("2026-01-01"), Error::UnsupportedState),
        ("deletedDate", json!("2026-01-01"), Error::UnsupportedState),
        ("reprompt", json!(1), Error::UnsupportedState),
        ("attachments", json!([{}]), Error::UnsupportedState),
        ("collectionIds", json!(["other"]), Error::UnsupportedState),
        ("secureNote", json!({"type":1}), Error::UnsupportedState),
        ("secureNote", json!([0]), Error::InvalidResponse),
        ("name", json!("cleartext"), Error::InvalidEncryptedTitle),
        ("notes", json!("cleartext"), Error::InvalidEncryptedNote),
        ("key", json!("cleartext"), Error::InvalidItemKey),
    ] {
        let mut bad = cipher("bad-item");
        bad[field] = value;
        assert!(
            matches!(
                decode_offline_fixture_collection(&body(&[good.clone(), bad])),
                Err(error) if error == expected
            ),
            "expected {expected:?} for {field}"
        );
    }
    for field in [
        "attachments",
        "collectionIds",
        "deletedDate",
        "id",
        "name",
        "organizationId",
    ] {
        let mut missing = cipher("missing-field");
        missing.as_object_mut().unwrap().remove(field);
        assert!(
            matches!(
                decode_offline_fixture_collection(&body(&[good.clone(), missing])),
                Err(Error::InvalidResponse)
            ),
            "missing {field}"
        );
    }
}

#[test]
fn enforces_shared_profile_and_json_validation() {
    let valid = String::from_utf8(body(&[cipher("synthetic-note")])).unwrap();
    for (from, to, expected) in [
        (
            ROUNDTRIP_ACCOUNT,
            "other@example.test",
            Error::ProfileMismatch,
        ),
        (
            r#""organizations":[]"#,
            r#""organizations":[{}]"#,
            Error::UnsupportedState,
        ),
        (
            r#""organizations":[]"#,
            r#""organizations":[],"organizations":[]"#,
            Error::InvalidResponse,
        ),
        (
            r#""domains":null"#,
            r#""domains":{}"#,
            Error::UnsupportedState,
        ),
        (
            r#""policiesNew":[]"#,
            r#""policiesNew":[{}]"#,
            Error::UnsupportedState,
        ),
        (
            r#""id":"synthetic-note""#,
            r#""id":"synthetic-note","id":"shadowed""#,
            Error::InvalidResponse,
        ),
        (
            r#""userKeyId":null"#,
            r#""userKeyId":null,"userKeyId":null"#,
            Error::InvalidResponse,
        ),
    ] {
        assert!(valid.contains(from));
        assert!(matches!(
            decode_offline_fixture_collection(valid.replace(from, to).as_bytes()),
            Err(error) if error == expected
        ));
    }
}

#[test]
fn bounds_count_and_body_before_returning_any_items() {
    assert!(matches!(
        decode_offline_fixture_collection(&body(&[])),
        Err(Error::NoteSelection)
    ));
    let mut max = (0..MAX_SYNC_ITEMS)
        .map(|i| cipher(&format!("generated-{i}")))
        .collect::<Vec<_>>();
    let mut exact = body(&max);
    exact.resize(MAX_SYNC_RESPONSE_BYTES, b' ');
    assert_eq!(
        decode_offline_fixture_collection(&exact).unwrap().len(),
        MAX_SYNC_ITEMS
    );
    exact.push(b' ');
    assert!(matches!(
        decode_offline_fixture_collection(&exact),
        Err(Error::InvalidResponse)
    ));
    max.push(cipher("too-many"));
    assert!(matches!(
        decode_offline_fixture_collection(&body(&max)),
        Err(Error::NoteSelection)
    ));
}

#[test]
fn enforces_encrypted_field_caps_below_the_document_cap() {
    use base64::{Engine, engine::general_purpose::STANDARD};

    let template = envelope();
    let (header, suffix) = template.split_once('|').unwrap();
    let (_, tag) = suffix.split_once('|').unwrap();
    for (field, block_bytes, expected) in [
        ("name", 4096, Error::InvalidEncryptedTitle),
        ("key", 4096, Error::InvalidItemKey),
        ("notes", 32 * 1024, Error::InvalidEncryptedNote),
    ] {
        let mut note = cipher("long-field");
        let encoded = STANDARD.encode(vec![0; block_bytes]);
        note[field] = json!(format!("{header}|{encoded}|{tag}"));
        let body = body(&[note]);
        assert!(body.len() < MAX_SYNC_RESPONSE_BYTES);
        assert!(
            matches!(decode_offline_fixture_collection(&body), Err(error) if error == expected)
        );
    }
}

#[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
#[test]
fn disposable_origin_has_three_fixed_routes_and_one_authorized_get() {
    let origin = crate::token::FixtureOrigin::Multi;
    let token = crate::FixtureEndpoint::MultiToken;
    let prelogin = crate::FixtureEndpoint::MultiPrelogin;
    assert_eq!(
        prelogin.url(),
        "https://127.0.0.1:18281/identity/accounts/prelogin/password"
    );
    assert_eq!(
        token.url(),
        "https://127.0.0.1:18281/identity/connect/token"
    );
    assert_eq!(
        origin.sync().url(),
        "https://127.0.0.1:18281/api/sync?excludeDomains=true"
    );
    assert!(!prelogin.is_sync());
    assert!(!token.is_sync());
    assert!(origin.sync().is_sync());
    assert!(
        crate::sync::fetch_multi_collection(b"", |_, _| panic!("no derivation without TLS"))
            .is_err()
    );
}

#[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
#[test]
fn bounded_exchange_projects_all_items_or_rejects_the_entire_snapshot() {
    use crate::sync::{SYNC_FIXTURE_PATH, SyncTransportError};
    use crate::testing::{
        PRELOGIN, Reply, certificate, ok_json, prelogin_reply, script, token_body, token_reply,
    };
    use crate::token::FixturePasswordAttempt;
    for (second, pass) in [("other", true), ("one", false)] {
        let cert = certificate("127.0.0.1");
        let raw = String::from_utf8(body(&[cipher("one"), cipher(second)])).unwrap();
        let result = script(
            &cert,
            &[
                prelogin_reply(&ok_json(PRELOGIN)),
                token_reply(&ok_json(&token_body(ROUNDTRIP_ACCOUNT, 615000))),
                Reply::get(SYNC_FIXTURE_PATH, super::BEARER, "", &ok_json(&raw)),
            ],
            |origin| {
                FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?
                    .exchange_projection(
                        std::time::Instant::now,
                        super::derive_ok,
                        decode_offline_fixture_collection,
                    )
            },
        );
        if pass {
            let (_, items) = result.unwrap();
            assert_eq!(items.len(), 2);
            assert_eq!(items[1].id(), "other");
        } else {
            assert_eq!(
                result.err(),
                Some(SyncTransportError::Rejected(Error::DuplicateItemId))
            );
        }
    }
}

#[test]
fn rejects_malformed_and_mismatched_details() {
    for bad in [
        json!({"number":"plain"}),
        json!({"number":false}),
        json!([]),
    ] {
        let mut card = cipher("card");
        card["type"] = json!(3);
        card["secureNote"] = Value::Null;
        card["card"] = bad;
        assert!(decode_offline_fixture_collection(&body(&[cipher("valid"), card])).is_err());
    }
    let mut note = cipher("note");
    note["identity"] = json!({});
    assert!(decode_offline_fixture_collection(&body(&[note])).is_err());
}

#[test]
fn personal_login_only_projects_exact_unrestricted_fields() {
    let mut item = cipher("login");
    item["type"] = json!(1);
    item["secureNote"] = Value::Null;
    item["notes"] = Value::Null;
    item["archivedDate"] = Value::Null;
    item["folderId"] = Value::Null;
    item["edit"] = json!(true);
    item["viewPassword"] = json!(true);
    item["permissions"] = json!({"delete":true,"restore":true});
    item["login"] = json!({"username":envelope(),"password":envelope(),"uri":envelope(),
        "uris":[{"uri":envelope(),"match":null}],"totp":null,"fido2Credentials":[]});
    let project = |v| decode_offline_fixture_collection(&body(&[v]));
    let supported = project(item.clone()).unwrap();
    assert!(
        supported[0]
            .encrypted_fields()
            .map(|(k, _)| k)
            .eq(["website", "username", "password"])
    );
    for pointer in [
        "/login/username",
        "/login/password",
        "/login/uri",
        "/login/uris",
        "/viewPassword",
        "/permissions",
        "/edit",
    ] {
        let mut bad = item.clone();
        *bad.pointer_mut(pointer).unwrap() = Value::Null;
        assert_eq!(project(bad).unwrap()[0].encrypted_fields().count(), 0);
    }
    for key in [
        "archivedDate",
        "folderId",
        "viewPassword",
        "permissions",
        "edit",
    ] {
        let mut missing = item.clone();
        missing.as_object_mut().unwrap().remove(key);
        assert_eq!(project(missing).unwrap()[0].encrypted_fields().count(), 0);
    }
    for (pointer, value) in [
        ("/login/totp", json!(envelope())),
        ("/login/fido2Credentials", json!([{}])),
        (
            "/login/uris",
            json!([{"uri":envelope()},{"uri":envelope()}]),
        ),
        ("/login/uri", json!("mismatch")),
        ("/login/uris/0/match", json!(1)),
        ("/viewPassword", json!(false)),
        ("/viewPassword", json!("true")),
        ("/permissions/delete", json!(false)),
        ("/edit", json!(false)),
    ] {
        let mut bad = item.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        assert_eq!(project(bad).unwrap()[0].encrypted_fields().count(), 0);
    }
    for parent in ["", "/login", "/login/uris/0", "/permissions"] {
        let mut bad = item.clone();
        bad.pointer_mut(parent).unwrap()["unknown"] = json!(true);
        assert_eq!(project(bad).unwrap()[0].encrypted_fields().count(), 0);
    }
    for (field, value) in [
        ("reprompt", json!(1)),
        ("organizationId", json!("org")),
        ("deletedDate", json!("date")),
        ("archivedDate", json!("date")),
    ] {
        let mut bad = item.clone();
        bad[field] = value;
        assert!(project(bad).is_err());
    }
    item["login"]["password"] = json!("plaintext");
    assert!(matches!(project(item), Err(Error::InvalidEncryptedField)));
}
