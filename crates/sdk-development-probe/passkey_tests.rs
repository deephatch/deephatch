//! Offline storage fidelity only. No usable passkey, relying party or authenticator.
use bitwarden_core::key_management::{KeySlotIds, SymmetricKeySlotId};
use bitwarden_crypto::{CompositeEncryptable, Decryptable, KeyStore, KeyStoreContext};
use bitwarden_vault::{Fido2CredentialFullView, Fido2CredentialView, Login, LoginView};
use serde_json::{Value, json};

fn synthetic_login() -> LoginView {
    let credential = |index: u8| Fido2CredentialView {
        credential_id: format!("fixture-id-{index}"),
        key_type: "public-key".into(),
        key_algorithm: "ECDSA".into(),
        key_curve: "P-256".into(),
        // An opaque non-key marker. Never generate or import a signing key.
        key_value: format!("NOT A PRIVATE KEY {index}"),
        rp_id: format!("service-{index}.invalid"),
        user_handle: (index == 1).then(|| "fixture-handle".into()),
        user_name: (index == 1).then(|| "sample@example.invalid".into()),
        counter: if index == 1 { "42" } else { "0" }.into(),
        rp_name: (index == 1).then(|| "Example service".into()),
        user_display_name: (index == 1).then(|| "Example 東京".into()),
        discoverable: (index == 1).to_string(),
        creation_date: format!("2025-01-0{index}T03:04:05.123Z")
            .parse()
            .unwrap_or_else(|_| panic!("invalid fixture date")),
    };
    LoginView {
        username: Some("synthetic-user".into()),
        password: None,
        password_revision_date: None,
        uris: None,
        totp: None,
        autofill_on_page_load: None,
        http_authentication_enabled: None,
        fido2_credentials: Some(vec![credential(1), credential(2)]),
    }
}

fn seal(view: &LoginView, ctx: &mut KeyStoreContext<KeySlotIds>, key: SymmetricKeySlotId) -> Value {
    let sealed: Login = view
        .encrypt_composite(ctx, key)
        .unwrap_or_else(|_| panic!("SDK Login encryption failed"));
    serde_json::to_value(sealed).unwrap_or_else(|_| panic!("SDK Login serialization failed"))
}

fn open_preserving(
    original: &LoginView,
    wire: Value,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<LoginView> {
    let sealed: Login = serde_json::from_value(wire).ok()?;
    // Ordinary SDK Login decryption may turn a field error into absence.
    // Independently require every credential to decrypt with the same SDK key.
    let credentials = sealed.fido2_credentials.as_ref()?;
    let opened: LoginView = sealed.decrypt(ctx, key).ok()?;
    let restored = opened.fido2_credentials.as_ref()?;
    if restored.is_empty() || credentials.len() != restored.len() {
        return None;
    }
    for (encrypted, actual) in credentials.iter().zip(restored) {
        let full: Fido2CredentialFullView = encrypted.decrypt(ctx, key).ok()?;
        if Fido2CredentialView::from(full) != *actual {
            return None;
        }
    }
    (opened.fido2_credentials == original.fido2_credentials).then_some(opened)
}

#[test]
fn every_passkey_field_survives_serialization_and_an_unrelated_login_edit() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let original = synthetic_login();
    let wire = seal(&original, &mut ctx, key);
    let plain = serde_json::to_value(&original).unwrap_or_else(|_| panic!("invalid fixture"));
    let rows = wire["fido2Credentials"]
        .as_array()
        .expect("missing credential list");
    assert!(rows.len() == 2);
    for (index, row) in rows.iter().enumerate() {
        let expected = plain["fido2Credentials"][index]
            .as_object()
            .expect("invalid fixture row");
        assert!(expected.len() == [13, 9][index]);
        assert!(
            row.as_object()
                .is_some_and(|fields| fields.len() == expected.len())
        );
        for (field, value) in expected {
            let stored = row.get(field).expect("missing stored field");
            // The SDK preserves the creation timestamp as plaintext metadata.
            assert!(stored.is_string() && (stored == value) == (field == "creationDate"));
        }
    }
    let mut restored =
        open_preserving(&original, wire, &mut ctx, key).expect("first round trip failed");
    assert!(restored == original);
    restored.username = Some("renamed-example".into());
    let edited = seal(&restored, &mut ctx, key);
    let reopened =
        open_preserving(&original, edited, &mut ctx, key).expect("second round trip failed");
    assert!(reopened == restored);
    assert!(reopened.fido2_credentials == original.fido2_credentials);
}

#[test]
fn passkey_proof_rejects_absence_malformed_fields_and_wrong_keys() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let other = ctx.generate_symmetric_key();
    let original = synthetic_login();
    let wire = seal(&original, &mut ctx, key);
    assert!(open_preserving(&original, wire.clone(), &mut ctx, other).is_none());
    for absent in [Value::Null, json!([])] {
        let mut incomplete = wire.clone();
        incomplete["fido2Credentials"] = absent;
        assert!(open_preserving(&original, incomplete, &mut ctx, key).is_none());
    }
    let mut truncated = wire.clone();
    truncated["fido2Credentials"].as_array_mut().unwrap().pop();
    assert!(open_preserving(&original, truncated, &mut ctx, key).is_none());
    let mut reordered = wire.clone();
    reordered["fido2Credentials"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert!(open_preserving(&original, reordered, &mut ctx, key).is_none());
    let mut missing = wire.clone();
    missing["fido2Credentials"][0]
        .as_object_mut()
        .unwrap()
        .remove("userHandle");
    assert!(open_preserving(&original, missing, &mut ctx, key).is_none());
    let mut malformed = wire.clone();
    malformed["fido2Credentials"][1]["keyValue"] = json!("not-an-envelope");
    assert!(open_preserving(&original, malformed, &mut ctx, key).is_none());
    let mut other_wire = seal(&original, &mut ctx, other);
    let mut mixed = wire;
    mixed["fido2Credentials"][1]["keyValue"] = other_wire["fido2Credentials"][1]["keyValue"].take();
    assert!(open_preserving(&original, mixed, &mut ctx, key).is_none());
}
