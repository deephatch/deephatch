use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{EncString, KeyStore, PrimitiveEncryptable};
use deephatch_core::SessionGate;
use deephatch_prelogin::{
    PasswordPrelogin,
    fixture_login::{LoginResponseError, PASSWORD_TOKEN_URL},
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};
use serde_json::{Value, json};

use crate::adapter::{AdapterError, ProbeKeyIds, VerifiedPrelogin, open_wire_note};

const SYNTHETIC_PASSWORD: &str = "offline-shape-test-password-never-registered";
const NOTE: &str = "Synthetic offline note; no vault was contacted";

fn fixture() -> (PasswordPrelogin, EncString, Value) {
    let prelogin = decode_fixture_prelogin(
        PASSWORD_PRELOGIN_URL,
        ROUNDTRIP_ACCOUNT,
        br#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#,
    )
    .expect("checked synthetic prelogin");
    let sdk = VerifiedPrelogin::from_validated(&prelogin).expect("test KDF mapping");
    let store: KeyStore<ProbeKeyIds> = KeyStore::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let note: EncString = NOTE.encrypt(&mut ctx, key).expect("SDK note encryption");
    let generated =
        MasterPasswordUnlockData::derive(SYNTHETIC_PASSWORD, sdk.kdf(), sdk.salt(), key, &ctx)
            .expect("SDK user-key wrapping");
    let wrapped = generated.master_key_wrapped_user_key.to_string();
    let wire = json!({
        "access_token":"offline-placeholder-not-a-token",
        "refresh_token":"offline-placeholder-not-a-token",
        "expires_in":7199,
        "token_type":"Bearer",
        "scope":"api offline_access",
        "ForcePasswordReset":false,
        "MasterPasswordPolicy":{"Object":"masterPasswordPolicy"},
        "PrivateKey":null,
        "AccountKeys":null,
        "Key":wrapped,
        "Kdf":0,
        "KdfIterations":615000,
        "KdfMemory":null,
        "KdfParallelism":null,
        "UserDecryptionOptions":{
            "HasMasterPassword":true,
            "Object":"userDecryptionOptions",
            "MasterPasswordUnlock":{
                "Kdf":{"KdfType":0,"Iterations":615000,"Memory":null,"Parallelism":null},
                "Salt":ROUNDTRIP_ACCOUNT,
                "MasterKeyWrappedUserKey":wrapped,
                "MasterKeyEncryptedUserKey":wrapped,
            }
        },
    });
    // Neither the generating store nor SDK unlock input leaves this function.
    (prelogin, note, wire)
}

#[test]
fn reviewed_response_reaches_sdk_unwrap_and_local_lock_revokes_note_access() {
    let (prelogin, encrypted_note, wire) = fixture();
    let body = serde_json::to_vec(&wire).unwrap();
    let mut gate = SessionGate::new();
    assert!(gate.permit().is_none());
    let attempt = gate.begin_unlock().unwrap();
    let decoded = open_wire_note(&prelogin, &body, SYNTHETIC_PASSWORD, &encrypted_note)
        .expect("decoded wrapped key opens synthetic note");
    assert!(gate.finish_unlock(attempt, Some(decoded)));
    let old = gate.permit().unwrap();
    assert_eq!(
        gate.with_session(&old, |s| s.matches_synthetic_note(NOTE)),
        Some(true)
    );
    gate.lock();
    assert!(gate.with_session(&old, |_| ()).is_none());
    let attempt = gate.begin_unlock().unwrap();
    let decoded = open_wire_note(&prelogin, &body, SYNTHETIC_PASSWORD, &encrypted_note).unwrap();
    assert!(gate.finish_unlock(attempt, Some(decoded)));
    assert!(gate.with_session(&old, |_| ()).is_none());
    assert_eq!(
        gate.with_session(&gate.permit().unwrap(), |s| s.matches_synthetic_note(NOTE)),
        Some(true)
    );
}

#[test]
fn invalid_state_and_wrong_password_leave_the_gate_locked() {
    let (prelogin, encrypted_note, mut wire) = fixture();
    let mut gate = SessionGate::new();
    let attempt = gate.begin_unlock().unwrap();
    let body = serde_json::to_vec(&wire).unwrap();
    let result = open_wire_note(
        &prelogin,
        &body,
        "deliberately wrong synthetic phrase",
        &encrypted_note,
    );
    assert!(matches!(&result, Err(AdapterError::UnlockFailed)));
    assert!(!gate.finish_unlock(attempt, result.ok()));
    assert!(gate.permit().is_none());

    wire["KdfIterations"] = json!(615001);
    wire["UserDecryptionOptions"]["MasterPasswordUnlock"]["Kdf"]["Iterations"] = json!(615001);
    let attempt = gate.begin_unlock().unwrap();
    let body = serde_json::to_vec(&wire).unwrap();
    let result = open_wire_note(&prelogin, &body, SYNTHETIC_PASSWORD, &encrypted_note);
    assert!(matches!(
        &result,
        Err(AdapterError::WireRejected(
            LoginResponseError::PreloginMismatch
        ))
    ));
    assert!(!gate.finish_unlock(attempt, result.ok()));
    assert!(gate.permit().is_none());

    wire["KdfIterations"] = json!(615000);
    wire["UserDecryptionOptions"]["MasterPasswordUnlock"]["Kdf"]["Iterations"] = json!(615000);
    wire["UserDecryptionOptions"]["MasterPasswordUnlock"]["Salt"] =
        json!(ROUNDTRIP_ACCOUNT.to_ascii_uppercase());
    let attempt = gate.begin_unlock().unwrap();
    let body = serde_json::to_vec(&wire).unwrap();
    let result = open_wire_note(&prelogin, &body, SYNTHETIC_PASSWORD, &encrypted_note);
    assert!(matches!(
        &result,
        Err(AdapterError::WireRejected(
            LoginResponseError::PreloginMismatch
        ))
    ));
    assert!(!gate.finish_unlock(attempt, result.ok()));
    assert!(gate.permit().is_none());
}

#[test]
fn shape_accepts_a_changed_tag_but_sdk_refuses_to_unlock() {
    let (prelogin, encrypted_note, mut wire) = fixture();
    let control = serde_json::to_vec(&wire).unwrap();
    assert!(
        open_wire_note(&prelogin, &control, SYNTHETIC_PASSWORD, &encrypted_note)
            .expect("unchanged envelope decrypts the same note")
            .matches_synthetic_note(NOTE)
    );
    let encrypted = wire["Key"].as_str().unwrap();
    let (head, tag) = encrypted.rsplit_once('|').unwrap();
    // Change one significant Base64 symbol while keeping the exact tag length
    // and padding. All data is generated by this test, offline.
    let alternate = if tag.starts_with('A') { 'B' } else { 'A' };
    let edited = format!("{head}|{alternate}{}", &tag[1..]);
    wire["Key"] = json!(edited);
    wire["UserDecryptionOptions"]["MasterPasswordUnlock"]["MasterKeyWrappedUserKey"] =
        json!(edited);
    wire["UserDecryptionOptions"]["MasterPasswordUnlock"]["MasterKeyEncryptedUserKey"] =
        json!(edited);
    let body = serde_json::to_vec(&wire).unwrap();
    assert!(
        deephatch_prelogin::fixture_login::decode_fixture_login(
            PASSWORD_TOKEN_URL,
            ROUNDTRIP_ACCOUNT,
            &prelogin,
            &body
        )
        .is_ok()
    );
    assert!(matches!(
        open_wire_note(&prelogin, &body, SYNTHETIC_PASSWORD, &encrypted_note),
        Err(AdapterError::UnlockFailed)
    ));
}
