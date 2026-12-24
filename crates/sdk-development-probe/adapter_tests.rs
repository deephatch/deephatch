use bitwarden_core::key_management::{MasterPasswordAuthenticationData, MasterPasswordUnlockData};
use bitwarden_crypto::{EncString, Kdf, KeyStore, PrimitiveEncryptable};
use deephatch_core::SessionGate;
use deephatch_prelogin::{
    decode_password_prelogin,
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};

use crate::adapter::{AdapterError, ProbeKeyIds, VerifiedPrelogin};

const PATTERN: &str = "synthetic-password-not-used-on-any-server";
const PBKDF: &[u8] = br#"{"salt":"Synthetic-Explicit@example.test","kdfSettings":{"kdfType":0,"iterations":615000}}"#;
const ARGON: &[u8] =
    br#"{"salt":null,"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}}"#;

fn derive(
    accepted: &deephatch_prelogin::PasswordPrelogin,
    auth: VerifiedPrelogin,
    unlock: VerifiedPrelogin,
    password: &str,
) -> MasterPasswordAuthenticationData {
    // Compare forwarding against the same SDK with manually constructed
    // settings. This is deliberately not a cryptographic known-answer test.
    let expected_kdf = match accepted.kdf().parameters().algorithm {
        0 => Kdf::PBKDF2 {
            iterations: std::num::NonZeroU32::new(615_000).unwrap(),
        },
        1 => Kdf::Argon2id {
            iterations: std::num::NonZeroU32::new(6).unwrap(),
            memory: std::num::NonZeroU32::new(32).unwrap(),
            parallelism: std::num::NonZeroU32::new(4).unwrap(),
        },
        _ => panic!("unexpected synthetic algorithm"),
    };
    let expected =
        MasterPasswordAuthenticationData::derive(password, &expected_kdf, accepted.salt())
            .expect("SDK direct synthetic reference");
    let actual = auth
        .derive_if_unlock_matches(&unlock, password)
        .expect("verified handoff");
    assert!(
        actual.master_password_authentication_hash == expected.master_password_authentication_hash
    );
    actual
}

#[test]
fn explicit_pbkdf2_handoff_keeps_raw_salt_and_matches_direct_sdk_invocation() {
    let accepted = decode_password_prelogin(PBKDF).unwrap();
    let independently_parsed = decode_password_prelogin(PBKDF).unwrap();
    let auth = VerifiedPrelogin::from_validated(&accepted).unwrap();
    let unlock = VerifiedPrelogin::from_validated(&independently_parsed).unwrap();
    assert_eq!(auth.salt(), "Synthetic-Explicit@example.test");
    assert!(matches!(auth.kdf(), Kdf::PBKDF2 { iterations } if iterations.get() == 615_000));
    let first = derive(&accepted, auth, unlock, PATTERN);
    let normalized = MasterPasswordAuthenticationData::derive(
        PATTERN,
        &first.kdf,
        "synthetic-explicit@example.test",
    )
    .expect("SDK normalized reference");
    assert!(
        first.master_password_authentication_hash == normalized.master_password_authentication_hash
    );
    let wrong = derive(
        &accepted,
        VerifiedPrelogin::from_validated(&accepted).unwrap(),
        VerifiedPrelogin::from_validated(&accepted).unwrap(),
        "wrong synthetic password",
    );
    assert!(first.master_password_authentication_hash != wrong.master_password_authentication_hash);
}

#[test]
fn fixture_argon2_handoff_uses_opt_in_decoder_and_exact_sdk_parameters() {
    assert!(decode_password_prelogin(ARGON).is_err());
    let accepted =
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, ARGON).unwrap();
    let independently_parsed =
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, ARGON).unwrap();
    let auth = VerifiedPrelogin::from_validated(&accepted).unwrap();
    let unlock = VerifiedPrelogin::from_validated(&independently_parsed).unwrap();
    assert_eq!(auth.salt(), ROUNDTRIP_ACCOUNT);
    assert!(
        matches!(auth.kdf(), Kdf::Argon2id { iterations, memory, parallelism } if (iterations.get(), memory.get(), parallelism.get()) == (6,32,4))
    );
    let _ = derive(&accepted, auth, unlock, PATTERN);
}

#[test]
fn mismatched_salt_or_kdf_is_classified_and_rejected() {
    let auth_result = decode_password_prelogin(PBKDF).unwrap();
    let auth = VerifiedPrelogin::from_validated(&auth_result).unwrap();
    for input in [
        br#"{"salt":"different","kdfSettings":{"kdfType":0,"iterations":615000}}"#.as_slice(),
        br#"{"salt":"Synthetic-Explicit@example.test","kdfSettings":{"kdfType":0,"iterations":615001}}"#.as_slice(),
    ] {
        let parsed = decode_password_prelogin(input).unwrap();
        let other = VerifiedPrelogin::from_validated(&parsed).unwrap();
        assert!(matches!(auth.derive_if_unlock_matches(&other, PATTERN), Err(AdapterError::AuthenticationUnlockMismatch)));
    }
}

#[test]
fn equal_salt_bytes_from_different_sources_do_not_authorize_unlock() {
    let server = br#"{"salt":"roundtrip@deephatch.test","kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}}"#;
    let fixture = decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, ARGON).unwrap();
    let server = decode_password_prelogin(server).unwrap();
    let auth = VerifiedPrelogin::from_validated(&fixture).unwrap();
    let unlock = VerifiedPrelogin::from_validated(&server).unwrap();
    assert!(matches!(
        auth.derive_if_unlock_matches(&unlock, PATTERN),
        Err(AdapterError::AuthenticationUnlockMismatch)
    ));
}

#[test]
fn sdk_unwrap_and_synthetic_note_read_require_a_current_session_permit() {
    let metadata =
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, ARGON).unwrap();
    let prelogin = VerifiedPrelogin::from_validated(&metadata).unwrap();
    let original: KeyStore<ProbeKeyIds> = KeyStore::default();
    let mut original = original.context();
    let key = original.generate_symmetric_key();
    let text = "DeepHatch offline fixture note";
    let encrypted: EncString = text.encrypt(&mut original, key).expect("SDK encrypt");
    let unlock =
        MasterPasswordUnlockData::derive(PATTERN, prelogin.kdf(), prelogin.salt(), key, &original)
            .expect("SDK synthetic wrapped key");
    drop(original);

    let mut gate = SessionGate::new();
    let wrong_attempt = gate.begin_unlock().unwrap();
    assert!(matches!(
        prelogin.open_synthetic_note(&unlock, "wrong synthetic password", &encrypted),
        Err(AdapterError::UnlockFailed)
    ));
    assert!(!gate.finish_unlock(wrong_attempt, None));
    assert!(gate.permit().is_none());

    let mut mismatched = unlock.clone();
    mismatched.salt = "other-synthetic@example.test".into();
    assert!(matches!(
        prelogin.open_synthetic_note(&mismatched, PATTERN, &encrypted),
        Err(AdapterError::AuthenticationUnlockMismatch)
    ));

    let attempt = gate.begin_unlock().unwrap();
    let session = prelogin
        .open_synthetic_note(&unlock, PATTERN, &encrypted)
        .expect("SDK unwrap");
    assert!(gate.finish_unlock(attempt, Some(session)));
    let old = gate.permit().unwrap();
    assert_eq!(
        gate.with_session(&old, |session| session.matches_synthetic_note(text)),
        Some(true)
    );
    gate.lock();
    assert!(
        gate.with_session(&old, |_| panic!("old permit reached SDK"))
            .is_none()
    );

    let attempt = gate.begin_unlock().unwrap();
    let session = prelogin
        .open_synthetic_note(&unlock, PATTERN, &encrypted)
        .expect("SDK re-unlock");
    assert!(gate.finish_unlock(attempt, Some(session)));
    assert!(
        gate.with_session(&old, |_| panic!("old permit crossed an unlock"))
            .is_none()
    );
    let current = gate.permit().unwrap();
    assert_eq!(
        gate.with_session(&current, |session| session.matches_synthetic_note(text)),
        Some(true)
    );
}
