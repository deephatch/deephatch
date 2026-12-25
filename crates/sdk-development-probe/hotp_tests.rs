//! Field storage only. These synthetic strings contain no usable Base32 secret.
use bitwarden_core::key_management::{KeySlotIds, SymmetricKeySlotId};
use bitwarden_crypto::{CompositeEncryptable, Decryptable, KeyStore, KeyStoreContext};
use bitwarden_vault::{Login, LoginView};
use serde_json::{Value, json};

// Keep these opaque. Do not parse, normalize or advance the counter.
const MARKER: &str =
    "otpauth://hotp/Example%3Aoffline?secret=%21%21%21&counter=0009007199254740993";
const STRIPPED: &str = "otpauth://hotp/Example%3Aoffline?secret=%21%21%21&counter=9007199254740993";
const ROUNDED: &str =
    "otpauth://hotp/Example%3Aoffline?secret=%21%21%21&counter=0009007199254740992";

fn fixture(marker: &str) -> LoginView {
    LoginView {
        username: Some("fictional".into()),
        password: None,
        password_revision_date: None,
        uris: None,
        totp: Some(marker.into()),
        autofill_on_page_load: None,
        http_authentication_enabled: None,
        fido2_credentials: None,
    }
}

fn seal(view: &LoginView, ctx: &mut KeyStoreContext<KeySlotIds>, key: SymmetricKeySlotId) -> Value {
    let login: Login = view
        .encrypt_composite(ctx, key)
        .unwrap_or_else(|_| panic!("SDK Login encryption failed"));
    let wire = serde_json::to_value(login).unwrap_or_else(|_| panic!("Login serialization failed"));
    assert!(wire["totp"].is_string() && wire["totp"].as_str() != view.totp.as_deref());
    wire
}

fn preserved(
    wire: Value,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<LoginView> {
    let login: Login = serde_json::from_value(wire).ok()?;
    // The ordinary SDK Login view can silently omit a failed field. Require
    // direct SDK decryption as well as an exact match to the known fixture.
    let field: String = login.totp.as_ref()?.decrypt(ctx, key).ok()?;
    let view: LoginView = login.decrypt(ctx, key).ok()?;
    (field == MARKER && view.totp.as_ref() == Some(&field)).then_some(view)
}

#[test]
fn opaque_hotp_marker_survives_an_unrelated_username_edit() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let original = fixture(MARKER);
    let wire = seal(&original, &mut ctx, key);
    let mut edited = preserved(wire, &mut ctx, key).expect("initial Login round trip failed");
    assert!(edited == original);
    edited.username = Some("renamed".into());
    let wire = seal(&edited, &mut ctx, key);
    let restored = preserved(wire, &mut ctx, key).expect("edited Login round trip failed");
    assert!(restored == edited && restored.totp == original.totp);
}

#[test]
fn rejects_validly_encrypted_but_changed_counter_text() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    for changed in [STRIPPED, ROUNDED] {
        let wire = seal(&fixture(changed), &mut ctx, key);
        assert!(preserved(wire, &mut ctx, key).is_none());
    }
}

#[test]
fn rejects_dropped_malformed_and_undecryptable_fields() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let other = ctx.generate_symmetric_key();
    let original = fixture(MARKER);
    let wire = seal(&original, &mut ctx, key);
    assert!(preserved(wire.clone(), &mut ctx, other).is_none());
    let mut missing = wire.clone();
    missing
        .as_object_mut()
        .expect("Login object")
        .remove("totp");
    assert!(preserved(missing, &mut ctx, key).is_none());
    let foreign = seal(&original, &mut ctx, other);
    for replacement in [
        Value::Null,
        json!("invalid-envelope"),
        foreign["totp"].clone(),
    ] {
        let mut changed = wire.clone();
        changed["totp"] = replacement;
        assert!(preserved(changed, &mut ctx, key).is_none());
    }
}
