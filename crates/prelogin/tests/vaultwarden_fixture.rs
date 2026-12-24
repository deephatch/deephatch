#![cfg(feature = "vaultwarden-loopback-fixture")]

use deephatch_core::kdf_policy::{AdvertisedKdf, KdfRejection};
use deephatch_prelogin::{
    MAX_PRELOGIN_BYTES, PreloginError, SaltSource, decode_password_prelogin,
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};

const NULL_SALT: &[u8] = br#"{"kdf":1,"kdfIterations":6,"kdfMemory":32,"kdfParallelism":4,
    "kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4},"salt":null}"#;

#[test]
fn explicit_fixture_null_uses_canonical_account_email_and_preserves_kdf() {
    let parsed = decode_fixture_prelogin(
        PASSWORD_PRELOGIN_URL,
        " RoundTrip@DEEPHATCH.TEST\t",
        NULL_SALT,
    )
    .unwrap();
    assert_eq!(parsed.salt(), ROUNDTRIP_ACCOUNT);
    assert_eq!(parsed.salt_source(), SaltSource::VaultwardenLoopbackAccount);
    assert_eq!(
        parsed.kdf().parameters(),
        AdvertisedKdf {
            algorithm: 1,
            iterations: 6,
            memory_mib: Some(32),
            parallelism: Some(4),
        }
    );
}

#[test]
fn enabling_the_feature_does_not_change_the_strict_decoder() {
    assert_eq!(
        decode_password_prelogin(NULL_SALT).err(),
        Some(PreloginError::MissingSalt)
    );
}

#[test]
fn rejects_other_origins_ports_paths_and_accounts() {
    for endpoint in [
        "http://127.0.0.1:18280/identity/accounts/prelogin/password",
        "https://localhost:18280/identity/accounts/prelogin/password",
        "https://127.0.0.1:18281/identity/accounts/prelogin/password",
        "https://127.0.0.1:18280/identity/accounts/prelogin",
        "https://127.0.0.1:18280/identity/accounts/prelogin/password?extra=1",
        "https://127.0.0.1:18280@attacker.invalid/identity/accounts/prelogin/password",
    ] {
        assert_eq!(
            decode_fixture_prelogin(endpoint, ROUNDTRIP_ACCOUNT, NULL_SALT).err(),
            Some(PreloginError::FixtureScopeMismatch)
        );
    }
    for email in [
        "fixture@deephatch.test",
        "roundtrip@example.com",
        "roundtrip@deephatch.test.invalid",
        "",
    ] {
        assert_eq!(
            decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, email, NULL_SALT).err(),
            Some(PreloginError::FixtureScopeMismatch)
        );
    }
}

#[test]
fn missing_salt_is_not_the_opt_in_null_salt_case() {
    let missing = br#"{"kdfSettings":{"kdfType":0,"iterations":600000}}"#;
    assert_eq!(
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, missing).err(),
        Some(PreloginError::MissingSalt)
    );
}

#[test]
fn explicit_server_salt_is_never_replaced() {
    let explicit =
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"  Keep-Mixed-Case  "}"#;
    let fixture =
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, explicit).unwrap();
    let strict = decode_password_prelogin(explicit).unwrap();
    for parsed in [fixture, strict] {
        assert_eq!(parsed.salt(), "  Keep-Mixed-Case  ");
        assert_eq!(parsed.salt_source(), SaltSource::Server);
    }
    let blank = br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"   "}"#;
    assert_eq!(
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, blank).err(),
        Some(PreloginError::InvalidSalt)
    );
}

#[test]
fn fixture_null_salt_still_requires_named_fields_at_both_object_boundaries() {
    for bad in [
        br#"[null,{"kdfType":1,"iterations":6,"memory":32,"parallelism":4},1,6,32,4]"#.as_slice(),
        br#"{"salt":null,"kdfSettings":[1,6,32,4]}"#,
    ] {
        assert_eq!(
            decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, bad).err(),
            Some(PreloginError::InvalidResponse)
        );
    }
}

#[test]
fn null_salt_does_not_relax_kdf_alias_or_wire_validation() {
    let cases: &[(&[u8], PreloginError)] = &[
        (br#"{"kdfSettings":{"kdfType":0,"iterations":599999},"salt":null}"#, PreloginError::RejectedKdf(KdfRejection::BelowSecurityFloor)),
        (br#"{"kdfSettings":{"kdfType":1,"iterations":5,"memory":256,"parallelism":4},"salt":null}"#, PreloginError::RejectedKdf(KdfRejection::AboveResourceCeiling)),
        (br#"{"kdf":1,"kdfIterations":7,"kdfMemory":32,"kdfParallelism":4,"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4},"salt":null}"#, PreloginError::ConflictingAliases),
        (br#"{"kdfSettings":{"kdfType":1,"iterations":-1,"memory":32,"parallelism":4},"salt":null}"#, PreloginError::InvalidResponse),
        (br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":null,"salt":null}"#, PreloginError::InvalidResponse),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, bytes).err(),
            Some(*expected)
        );
    }
    assert_eq!(
        decode_fixture_prelogin(
            PASSWORD_PRELOGIN_URL,
            ROUNDTRIP_ACCOUNT,
            &vec![b' '; MAX_PRELOGIN_BYTES + 1]
        )
        .err(),
        Some(PreloginError::ResponseTooLarge)
    );
}

#[cfg(feature = "vaultwarden-live-multi-login-fixture")]
#[test]
fn multi_item_and_standing_origins_cannot_exchange_provenance() {
    use deephatch_prelogin::{
        fixture_login::{
            LoginResponseError, MULTI_TOKEN_URL, PASSWORD_TOKEN_URL, decode_fixture_login,
            decode_multi_login,
        },
        vaultwarden_loopback_fixture::{MULTI_PRELOGIN_URL, decode_multi_prelogin},
    };
    let multi = decode_multi_prelogin(MULTI_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, NULL_SALT).unwrap();
    let standing =
        decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, NULL_SALT).unwrap();
    assert_eq!(multi.salt_source(), SaltSource::VaultwardenMultiAccount);
    assert_eq!(multi.salt(), ROUNDTRIP_ACCOUNT);
    for (url, account) in [
        (PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT),
        (MULTI_PRELOGIN_URL, "wrong@deephatch.test"),
    ] {
        assert_eq!(
            decode_multi_prelogin(url, account, NULL_SALT).err(),
            Some(PreloginError::FixtureScopeMismatch)
        );
    }
    assert_eq!(
        decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, &multi, b"{}").err(),
        Some(LoginResponseError::FixtureScopeMismatch)
    );
    for (url, attempt) in [(MULTI_TOKEN_URL, &standing), (PASSWORD_TOKEN_URL, &multi)] {
        assert_eq!(
            decode_multi_login(url, ROUNDTRIP_ACCOUNT, attempt, b"{}").err(),
            Some(LoginResponseError::FixtureScopeMismatch)
        );
    }
    assert_eq!(
        decode_multi_login(MULTI_TOKEN_URL, ROUNDTRIP_ACCOUNT, &multi, b"{}").err(),
        Some(LoginResponseError::InvalidResponse)
    );
}
