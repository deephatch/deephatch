#![cfg(feature = "vaultwarden-loopback-login-fixture")]

use deephatch_prelogin::vaultwarden_loopback_fixture::{
    PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
};
use deephatch_prelogin::{
    PasswordPrelogin, decode_password_prelogin,
    fixture_login::{
        LoginResponseError as Error, MAX_LOGIN_RESPONSE_BYTES, PASSWORD_TOKEN_URL,
        decode_fixture_login,
    },
};
use serde_json::{Value, json};

// Synthetic placeholders only. The envelope looks like an EncString but its
// components are dummy bytes, not a real wrap or a known-answer crypto vector.
const WRAP: &str = "2.AAAAAAAAAAAAAAAAAAAAAA==|AAAAAAAAAAAAAAAAAAAAAA==|AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
const PRELOGIN: &[u8] =
    br#"{"salt":null,"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}}"#;

fn prelogin() -> PasswordPrelogin {
    decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, PRELOGIN)
        .expect("synthetic prelogin")
}

fn success() -> serde_json::Value {
    serde_json::json!({
        "access_token": "dummy-access-not-a-jwt",
        "refresh_token": "dummy-refresh-not-a-jwt",
        "expires_in": 7199,
        "token_type": "Bearer",
        "scope": "api offline_access",
        "PrivateKey": "dummy-private-material",
        "AccountKeys": {
            "publicKeyEncryptionKeyPair": {
                "wrappedPrivateKey": "dummy-private-material",
                "publicKey": "dummy-public-key",
                "Object": "publicKeyEncryptionKeyPair"
            },
            "Object": "privateKeys"
        },
        "Kdf": 1,
        "KdfIterations": 6,
        "KdfMemory": 32,
        "KdfParallelism": 4,
        "Key": WRAP,
        "ForcePasswordReset": false,
        "MasterPasswordPolicy": {"Object":"masterPasswordPolicy"},
        "UserDecryptionOptions": {
            "Object": "userDecryptionOptions",
            "HasMasterPassword": true,
            "MasterPasswordUnlock": {
                "Kdf": {"KdfType":1,"Iterations":6,"Memory":32,"Parallelism":4},
                "Salt": ROUNDTRIP_ACCOUNT,
                "MasterKeyWrappedUserKey": WRAP,
                "MasterKeyEncryptedUserKey": WRAP
            }
        }
    })
}

#[test]
fn accepts_pinned_fixture_shape_with_modern_unlock_and_matching_aliases() {
    let prelogin = prelogin();
    let wire = serde_json::to_vec(&success()).unwrap();
    let unlock = decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin, &wire)
        .expect("source-shaped synthetic success");
    drop(wire);
    assert_eq!(unlock.kdf(), prelogin.kdf());
    assert_eq!(unlock.salt(), prelogin.salt());
    assert_eq!(unlock.wrapped_user_key(), WRAP);
}

#[test]
fn accepts_pbkdf2_null_optional_keys_and_memory_fields() {
    let prelogin = decode_fixture_prelogin(
        PASSWORD_PRELOGIN_URL,
        ROUNDTRIP_ACCOUNT,
        br#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#,
    )
    .expect("synthetic PBKDF2 prelogin");
    let mut v = success();
    v["PrivateKey"] = Value::Null;
    v["AccountKeys"] = Value::Null;
    v["Kdf"] = json!(0);
    v["KdfIterations"] = json!(615_000);
    v["KdfMemory"] = Value::Null;
    v["KdfParallelism"] = Value::Null;
    v["UserDecryptionOptions"]["MasterPasswordUnlock"]["Kdf"] =
        json!({"KdfType":0,"Iterations":615_000,"Memory":null,"Parallelism":null});
    let wire = serde_json::to_vec(&v).unwrap();
    let unlock = decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin, &wire)
        .expect("source-shaped PBKDF2 response without the optional account keypair");
    assert_eq!(unlock.kdf(), prelogin.kdf());
    assert_eq!(unlock.wrapped_user_key(), WRAP);
}

fn reject(wire: &[u8], expected: Error) {
    let result = decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin(), wire);
    assert_eq!(result.err(), Some(expected));
}

fn reject_value(value: Value, expected: Error) {
    reject(&serde_json::to_vec(&value).unwrap(), expected);
}

#[test]
fn requires_the_exact_fixture_context_and_provenance() {
    let wire = serde_json::to_vec(&success()).unwrap();
    let prelogin = prelogin();
    for (url, account) in [
        (PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT),
        (
            "https://127.0.0.1:18280/identity/connect/token?x=1",
            ROUNDTRIP_ACCOUNT,
        ),
        (PASSWORD_TOKEN_URL, "other@deephatch.test"),
    ] {
        assert_eq!(
            decode_fixture_login(url, account, &prelogin, &wire).err(),
            Some(Error::FixtureScopeMismatch)
        );
    }
    let server_prelogin = decode_password_prelogin(&serde_json::to_vec(&json!({"salt":ROUNDTRIP_ACCOUNT,"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}})).unwrap()).ok().unwrap();
    assert_eq!(
        decode_fixture_login(
            PASSWORD_TOKEN_URL,
            ROUNDTRIP_ACCOUNT,
            &server_prelogin,
            &wire
        )
        .err(),
        Some(Error::FixtureScopeMismatch)
    );
}

#[test]
fn rejects_absent_null_or_different_raw_salt() {
    for salt in [
        Value::Null,
        json!(""),
        json!("Roundtrip@deephatch.test"),
        json!(" roundtrip@deephatch.test"),
    ] {
        let mut v = success();
        v["UserDecryptionOptions"]["MasterPasswordUnlock"]["Salt"] = salt;
        let wire = serde_json::to_vec(&v).unwrap();
        assert!(
            decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin(), &wire)
                .is_err()
        );
    }
    let mut v = success();
    v["UserDecryptionOptions"]["MasterPasswordUnlock"]
        .as_object_mut()
        .unwrap()
        .remove("Salt");
    reject_value(v, Error::InvalidResponse);
}

#[test]
fn rejects_a_valid_but_different_unlock_kdf() {
    let mut v = success();
    v["KdfIterations"] = json!(5);
    v["UserDecryptionOptions"]["MasterPasswordUnlock"]["Kdf"]["Iterations"] = json!(5);
    reject_value(v, Error::PreloginMismatch);
}

#[test]
fn rejects_out_of_policy_and_malformed_unlock_kdf() {
    for (iterations, expected) in [
        (json!(2), Error::RejectedKdf),
        (json!(42), Error::RejectedKdf),
        (json!(-1), Error::InvalidResponse),
        (json!(4_294_967_296_u64), Error::InvalidResponse),
        (json!(6.0), Error::InvalidResponse),
        (json!("6"), Error::InvalidResponse),
    ] {
        let mut v = success();
        v["UserDecryptionOptions"]["MasterPasswordUnlock"]["Kdf"]["Iterations"] = iterations;
        reject_value(v, expected);
    }
}

#[test]
fn rejects_conflicting_or_incomplete_legacy_aliases() {
    let mut v = success();
    v["KdfMemory"] = json!(64);
    reject_value(v, Error::ConflictingAliases);
    let mut v = success();
    v.as_object_mut().unwrap().remove("KdfIterations");
    reject_value(v, Error::ConflictingAliases);
    let mut v = success();
    v["Key"] = json!("other-wrap");
    reject_value(v, Error::ConflictingAliases);
    let mut v = success();
    v["UserDecryptionOptions"]["MasterPasswordUnlock"]["MasterKeyEncryptedUserKey"] =
        json!("other-wrap");
    reject_value(v, Error::ConflictingAliases);
}

#[test]
fn accepts_modern_only_but_does_not_fall_back_to_legacy_key() {
    let mut v = success();
    for name in ["Key", "Kdf", "KdfIterations", "KdfMemory", "KdfParallelism"] {
        v.as_object_mut().unwrap().remove(name);
    }
    let unlock = &mut v["UserDecryptionOptions"]["MasterPasswordUnlock"];
    unlock
        .as_object_mut()
        .unwrap()
        .remove("MasterKeyEncryptedUserKey");
    let wire = serde_json::to_vec(&v).unwrap();
    assert!(
        decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin(), &wire).is_ok()
    );
    let unlock = &mut v["UserDecryptionOptions"]["MasterPasswordUnlock"];
    unlock
        .as_object_mut()
        .unwrap()
        .remove("MasterKeyWrappedUserKey");
    unlock["MasterKeyEncryptedUserKey"] = json!(WRAP);
    reject_value(v, Error::InvalidResponse);
}

#[test]
fn rejects_unsupported_password_states_and_auth_error_envelopes() {
    let mut v = success();
    v["ForcePasswordReset"] = json!(true);
    reject_value(v, Error::UnsupportedState);
    let mut v = success();
    v["UserDecryptionOptions"]["HasMasterPassword"] = json!(false);
    reject_value(v, Error::UnsupportedState);
    let mut v = success();
    v["MasterPasswordPolicy"]["EnforceOnLogin"] = json!(true);
    reject_value(v, Error::InvalidResponse);
    let mut v = success();
    v["UserDecryptionOptions"]["TrustedDeviceOption"] = Value::Null;
    reject_value(v, Error::InvalidResponse);
    let mut v = success();
    v["TwoFactorToken"] = json!("unexpected-synthetic-field");
    reject_value(v, Error::InvalidResponse);
    reject_value(
        json!({"error":"invalid_grant","TwoFactorProviders":["0"]}),
        Error::InvalidResponse,
    );
}

#[test]
fn rejects_missing_or_malformed_success_metadata() {
    for (field, value) in [
        ("access_token", json!("")),
        ("refresh_token", json!("dummy\nvalue")),
        ("expires_in", json!(0)),
        ("token_type", json!("Other")),
        ("scope", json!("api")),
    ] {
        let mut v = success();
        v[field] = value;
        reject_value(v, Error::UnsupportedState);
    }
    let mut v = success();
    v.as_object_mut().unwrap().remove("access_token");
    reject_value(v, Error::InvalidResponse);
}

#[test]
fn rejects_duplicate_unknown_non_object_and_malformed_json() {
    let wire = success().to_string();
    let duplicate = format!("{{\"access_token\":\"duplicate-synthetic\",{}", &wire[1..]);
    reject(duplicate.as_bytes(), Error::InvalidResponse);
    let duplicate_nested = wire.replace(
        "\"Iterations\":6",
        "\"Iterations\":6,\"Itera\\u0074ions\":6",
    );
    assert_ne!(wire, duplicate_nested);
    reject(duplicate_nested.as_bytes(), Error::InvalidResponse);
    let mut v = success();
    v["UserDecryptionOptions"] = json!([
        "userDecryptionOptions",
        true,
        v["UserDecryptionOptions"]["MasterPasswordUnlock"]
    ]);
    reject_value(v, Error::InvalidResponse);
    for bytes in [b"[]".as_slice(), b"null", b"{", b"\xff"] {
        reject(bytes, Error::InvalidResponse);
    }
    reject(format!("{wire}{{}}").as_bytes(), Error::InvalidResponse);
}

#[test]
fn requires_string_markers_not_object_wrapped_enum_values() {
    for (path, marker) in [
        ("/MasterPasswordPolicy/Object", "masterPasswordPolicy"),
        ("/UserDecryptionOptions/Object", "userDecryptionOptions"),
        ("/AccountKeys/Object", "privateKeys"),
        (
            "/AccountKeys/publicKeyEncryptionKeyPair/Object",
            "publicKeyEncryptionKeyPair",
        ),
    ] {
        let mut v = success();
        *v.pointer_mut(path).unwrap() = json!({(marker):null});
        let wire = serde_json::to_vec(&v).unwrap();
        assert!(
            decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin(), &wire)
                .is_err(),
            "non-string marker at {path}"
        );
    }
}

#[test]
fn enforces_the_exact_body_cap_before_parsing() {
    let mut wire = serde_json::to_vec(&success()).unwrap();
    wire.resize(MAX_LOGIN_RESPONSE_BYTES, b' ');
    assert!(
        decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin(), &wire).is_ok()
    );
    wire.push(b' ');
    reject(&wire, Error::ResponseTooLarge);
    wire[0] = 0xff;
    reject(&wire, Error::ResponseTooLarge);
}

#[test]
fn rejects_wrong_wrap_type_base64_and_component_lengths() {
    let (iv, tail) = WRAP.strip_prefix("2.").unwrap().split_once('|').unwrap();
    let (data, tag) = tail.split_once('|').unwrap();
    for wrap in [
        format!("0.{iv}|{data}"),
        format!("7.{data}"),
        format!("2.{iv}|{data}|{tag}|extra"),
        format!("2.{iv}|{data}|not_base64"),
        format!("2.{iv}|AA==|{tag}"),
        format!("2.AA==|{data}|{tag}"),
        format!("2.{iv}|{data}|AA=="),
        format!("2.{iv}|{data}|{}", tag.trim_end_matches('=')),
        format!("2.{iv}||{tag}"),
        "A".repeat(4097),
    ] {
        let mut v = success();
        v["Key"] = json!(wrap);
        let u = &mut v["UserDecryptionOptions"]["MasterPasswordUnlock"];
        u["MasterKeyWrappedUserKey"] = json!(wrap);
        u["MasterKeyEncryptedUserKey"] = json!(wrap);
        reject_value(v, Error::InvalidWrappedKey);
    }
}

#[test]
fn errors_have_only_fixed_categories_even_with_sensitive_looking_input() {
    let prelogin = prelogin();
    let mut wrong_type = success();
    wrong_type["access_token"] = json!({"typed-mismatch-do-not-echo": true});
    let mut unknown = success();
    unknown["unknown-field-do-not-echo"] = json!("dummy-value");
    for value in [wrong_type, unknown] {
        let wire = serde_json::to_vec(&value).unwrap();
        let err = decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &prelogin, &wire)
            .err()
            .unwrap();
        assert_eq!(format!("{err:?}"), "InvalidResponse");
    }
}
