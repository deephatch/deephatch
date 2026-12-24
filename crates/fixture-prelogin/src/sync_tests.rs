//! All requests in this file go to disposable TLS listeners on 127.0.0.1.
//! The scripted sequence is exactly: prelogin POST, token POST, then at most
//! one authorized sync GET. Any unexpected extra connection fails the test.
use std::{
    io::ErrorKind,
    time::{Duration, Instant},
};

use deephatch_prelogin::{
    fixture_login::LoginResponseError, vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT,
};
use zeroize::Zeroizing;

use super::{MAX_SYNC_RESPONSE_BYTES, SYNC_FIXTURE_PATH, SyncResponseError, SyncTransportError};
use crate::testing::{
    CREDENTIAL_REJECTION, DUMMY, PRELOGIN, Reply, begin_and_exchange, bind, certificate, envelope,
    ok_json, prelogin_reply, response, script, token_body, token_body_with, token_reply,
};
use crate::token::{FixturePasswordAttempt, TokenTransportError};

const BEARER: &str = "Bearer synthetic-placeholder";

#[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
#[path = "multi_sync_tests.rs"]
mod multi;

fn derive_ok(
    params: (i64, u32, Option<u32>, Option<u32>),
    salt: &str,
) -> Result<Zeroizing<[u8; 32]>, ()> {
    assert_eq!(params, (0, 615000, None, None));
    assert_eq!(salt, ROUNDTRIP_ACCOUNT);
    Ok(Zeroizing::new(DUMMY))
}

fn note_cipher(notes: &str, key: Option<&str>) -> String {
    let key_json = match key {
        Some(key) => format!(r#""{key}""#),
        None => "null".to_owned(),
    };
    // Project only the fields the probe uses; the pinned server also emits
    // name, dates and other cipher metadata that must not affect selection.
    format!(
        r#"{{"object":"cipherDetails","id":"synthetic-note-id","name":"ignored-encrypted-title","creationDate":"2026-01-01T00:00:00Z","type":2,"organizationId":null,"deletedDate":null,"reprompt":0,"notes":"{notes}","key":{key_json},"secureNote":{{"type":0}},"attachments":null,"collectionIds":[]}}"#
    )
}

/// A standard sync document for the synthetic profile with the given ciphers
/// JSON (already-encoded elements or empty for no ciphers).
fn sync_body(email: &str, ciphers: &str) -> String {
    format!(
        r#"{{"profile":{{"email":"{email}","object":"profile","id":"synthetic-profile-id","organizations":[]}},"folders":[],"collections":[],"policies":[],"policiesNew":[],"ciphers":[{ciphers}],"domains":null,"sends":[],"userDecryption":{{"masterPasswordUnlock":null,"userKeyId":null}},"object":"sync"}}"#
    )
}

/// Replace exact substrings of the standard cipher to derive a rejected variant.
fn cipher_variant(replacements: &[(&str, &str)]) -> String {
    let mut cipher = note_cipher(&envelope(), None);
    for (from, to) in replacements {
        assert!(cipher.contains(from), "variant anchor missing: {from}");
        cipher = cipher.replace(from, to);
    }
    cipher
}

fn exchange_and_sync(sync_raw: &str) -> Result<super::FixtureSyncRead, SyncTransportError> {
    exchange_and_sync_token(
        &ok_json(&token_body(ROUNDTRIP_ACCOUNT, 615000)),
        BEARER,
        sync_raw,
    )
}

fn exchange_and_sync_token(
    token_raw: &str,
    expected_bearer: &str,
    sync_raw: &str,
) -> Result<super::FixtureSyncRead, SyncTransportError> {
    let cert = certificate("127.0.0.1");
    script(
        &cert,
        &[
            prelogin_reply(&ok_json(PRELOGIN)),
            token_reply(token_raw),
            Reply::get(SYNC_FIXTURE_PATH, expected_bearer, "", sync_raw),
        ],
        |origin| {
            let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
            attempt.exchange_and_sync(derive_ok)
        },
    )
}

#[test]
fn pinned_sync_path_has_no_extra_separator() {
    assert_eq!(
        super::sync_fixture_url(),
        "https://127.0.0.1:18280/api/sync?excludeDomains=true"
    );
}

#[test]
fn fixture_credential_rejection_at_token_stage_prevents_sync() {
    let rejected = response(
        "400 Bad Request",
        "Content-Type: application/json\r\n",
        CREDENTIAL_REJECTION,
    );
    let cert = certificate("127.0.0.1");
    let result = script(
        &cert,
        &[prelogin_reply(&ok_json(PRELOGIN)), token_reply(&rejected)],
        |origin| {
            FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?
                .exchange_and_sync(derive_ok)
        },
    );
    assert!(matches!(
        result,
        Err(SyncTransportError::Token(
            TokenTransportError::InvalidFixtureCredentials
        ))
    ));
    assert!(matches!(
        exchange_and_sync(&rejected),
        Err(SyncTransportError::UnexpectedStatus)
    ));
}

#[test]
fn missing_personal_note_fields_or_profile_organizations_are_rejected() {
    let body = sync_body(ROUNDTRIP_ACCOUNT, &note_cipher(&envelope(), None));
    for field in [
        r#""organizationId":null,"#,
        r#""deletedDate":null,"#,
        r#""attachments":null,"#,
        r#""domains":null,"#,
    ] {
        let changed = body.replace(field, "");
        assert_ne!(changed, body);
        assert!(matches!(
            exchange_and_sync(&ok_json(&changed)),
            Err(SyncTransportError::Rejected(
                SyncResponseError::InvalidResponse
            ))
        ));
    }
    let member = body.replace(r#""organizations":[]"#, r#""organizations":[{}]"#);
    assert_ne!(member, body);
    assert!(matches!(
        exchange_and_sync(&ok_json(&member)),
        Err(SyncTransportError::Rejected(
            SyncResponseError::UnsupportedState
        ))
    ));
}

#[test]
fn one_exchange_then_one_authorized_get_returns_the_selected_note() {
    let read = exchange_and_sync(&ok_json(&sync_body(
        ROUNDTRIP_ACCOUNT,
        &note_cipher(&envelope(), None),
    )))
    .expect("all three fixture requests completed");
    assert_eq!(read.unlock().wrapped_user_key(), envelope());
    assert_eq!(read.unlock().salt(), ROUNDTRIP_ACCOUNT);
    assert_eq!(read.encrypted_note(), envelope());
    assert!(read.item_key().is_none());
}

#[test]
fn the_optional_item_key_is_returned_when_present() {
    let read = exchange_and_sync(&ok_json(&sync_body(
        ROUNDTRIP_ACCOUNT,
        &note_cipher(&envelope(), Some(&envelope())),
    )))
    .expect("all three fixture requests completed");
    assert_eq!(read.item_key(), Some(envelope().as_str()));
}

#[test]
fn user_decryption_metadata_is_never_used() {
    let mut body = sync_body(ROUNDTRIP_ACCOUNT, &note_cipher(&envelope(), None));
    body = body.replace(
        r#""userDecryption":{"masterPasswordUnlock":null,"userKeyId":null}"#,
        r#""userDecryption":{"masterPasswordUnlock":{"junk":[1,2,3]},"userKeyId":"x"}"#,
    );
    assert!(
        exchange_and_sync(&ok_json(&body)).is_ok(),
        "unused metadata must not block the read"
    );
}

#[test]
fn an_invalid_token_response_prevents_the_sync() {
    let result = begin_and_exchange(PRELOGIN, &ok_json("{"), |attempt| {
        attempt.exchange_and_sync(derive_ok)
    });
    assert!(matches!(
        result,
        Err(SyncTransportError::Token(TokenTransportError::Rejected(
            LoginResponseError::InvalidResponse
        )))
    ));
}

#[test]
fn invalid_or_oversized_bearers_never_request_the_sync() {
    for access_token in [
        "synthetic,placeholder",
        "ab=cd",
        "=leading",
        "====",
        "spaced out",
        &"a".repeat(4097),
    ] {
        let result = begin_and_exchange(
            PRELOGIN,
            &ok_json(&token_body_with(ROUNDTRIP_ACCOUNT, 615000, access_token)),
            |attempt| attempt.exchange_and_sync(derive_ok),
        );
        assert!(
            matches!(
                result,
                Err(SyncTransportError::BearerRejected
                    | SyncTransportError::Token(TokenTransportError::Rejected(
                        LoginResponseError::UnsupportedState
                    )))
            ),
            "bearer must be rejected: {access_token}"
        );
    }
}

#[test]
fn trailing_b64token_padding_is_acceptable() {
    let read = exchange_and_sync_token(
        &ok_json(&token_body_with(
            ROUNDTRIP_ACCOUNT,
            615000,
            "synthetic-placeholder=",
        )),
        "Bearer synthetic-placeholder=",
        &ok_json(&sync_body(
            ROUNDTRIP_ACCOUNT,
            &note_cipher(&envelope(), None),
        )),
    )
    .expect("padding-bearing bearer is valid");
    assert_eq!(read.encrypted_note(), envelope());
}

#[test]
fn a_stale_attempt_never_exchanges_or_syncs() {
    let cert = certificate("127.0.0.1");
    let result = script(&cert, &[prelogin_reply(&ok_json(PRELOGIN))], |origin| {
        let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
        let late = Instant::now() + Duration::from_secs(60);
        let mut clock = [late, late, late].into_iter();
        attempt.exchange_and_sync_with_clock(|| clock.next().unwrap(), derive_ok)
    });
    assert!(matches!(
        result,
        Err(SyncTransportError::Token(
            TokenTransportError::ExpiredAttempt
        ))
    ));
}

#[test]
fn expiry_between_exchange_and_sync_never_requests_the_sync() {
    let cert = certificate("127.0.0.1");
    let result = script(
        &cert,
        &[
            prelogin_reply(&ok_json(PRELOGIN)),
            token_reply(&ok_json(&token_body(ROUNDTRIP_ACCOUNT, 615000))),
        ],
        |origin| {
            let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
            let base = Instant::now();
            let mut clock = [
                base,
                base,
                base + Duration::from_secs(60), // past the 30 s attempt lifetime
            ]
            .into_iter();
            attempt.exchange_and_sync_with_clock(|| clock.next().unwrap(), derive_ok)
        },
    );
    assert!(matches!(result, Err(SyncTransportError::ExpiredAttempt)));
}

#[test]
fn the_sync_redirect_is_not_followed() {
    let canary = bind();
    let headers = format!(
        "Location: https://{}/other\r\nContent-Length: 0\r\n",
        canary.local_addr().unwrap()
    );
    let result = exchange_and_sync(&response("307 Temporary Redirect", &headers, ""));
    assert!(matches!(result, Err(SyncTransportError::UnexpectedStatus)));
    assert_eq!(
        canary.accept().unwrap_err().kind(),
        ErrorKind::WouldBlock,
        "the sync redirect must not be followed"
    );
}

#[test]
fn rejects_bad_sync_status_media_encoding_and_malformed_json() {
    for (status, headers, error) in [
        (
            "201 Created",
            "Content-Type: application/json\r\n",
            SyncTransportError::UnexpectedStatus,
        ),
        (
            "200 OK",
            "Content-Type: text/html\r\n",
            SyncTransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Type: application/json\r\n",
            SyncTransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Encoding: gzip\r\n",
            SyncTransportError::UnexpectedEncoding,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\n",
            SyncTransportError::Rejected(SyncResponseError::InvalidResponse),
        ),
    ] {
        assert!(
            matches!(
                exchange_and_sync(&response(status, headers, "{")),
                Err(e) if e == error
            ),
            "expected {error:?} for {status} / {headers}"
        );
    }
}

#[test]
fn enforces_the_sync_body_cap() {
    let mut exact = sync_body(ROUNDTRIP_ACCOUNT, &note_cipher(&envelope(), None));
    exact.extend(std::iter::repeat_n(
        ' ',
        MAX_SYNC_RESPONSE_BYTES - exact.len(),
    ));
    assert_eq!(exact.len(), MAX_SYNC_RESPONSE_BYTES);
    assert!(
        exchange_and_sync(&ok_json(&exact)).is_ok(),
        "exact cap must pass"
    );
    let over = format!("{exact} ");
    assert!(matches!(
        exchange_and_sync(&ok_json(&over)),
        Err(SyncTransportError::ResponseTooLarge)
    ));
}

#[test]
fn rejects_truncated_sync_body_and_oversized_headers() {
    let truncated = response(
        "200 OK",
        "Content-Type: application/json\r\nContent-Length: 20\r\n",
        "{}",
    );
    assert!(matches!(
        exchange_and_sync(&truncated),
        Err(SyncTransportError::BodyReadFailed)
    ));
    let oversized = response(
        "200 OK",
        &format!(
            "Content-Type: application/json\r\nX-Extra: {}\r\n",
            "a".repeat(16_384)
        ),
        "{}",
    );
    assert!(matches!(
        exchange_and_sync(&oversized),
        Err(SyncTransportError::RequestFailed)
    ));
}

#[test]
fn rejects_wrong_profiles_and_unsupported_sync_state() {
    let note = note_cipher(&envelope(), None);
    for (body, error) in [
        (
            sync_body("roundtrip@DEEPHATCH.TEST", &note),
            SyncResponseError::ProfileMismatch,
        ),
        (
            sync_body("someone-else@deephatch.test", &note),
            SyncResponseError::ProfileMismatch,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""object":"profile""#, r#""object":"user""#),
            SyncResponseError::ProfileMismatch,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""folders":[]"#, r#""folders":[{"id":"f"}]"#),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""collections":[]"#, r#""collections":[{"id":"c"}]"#),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""policies":[]"#, r#""policies":[{"id":"p"}]"#),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""policiesNew":[]"#, r#""policiesNew":[{"id":"p"}]"#),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note).replace(r#""sends":[]"#, r#""sends":[{"id":"s"}]"#),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, ""),
            SyncResponseError::NoteSelection,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &format!("{note},{note}")),
            SyncResponseError::NoteSelection,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"type\":2", "\"type\":1")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"organizationId\":null", "\"organizationId\":\"org\"")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[(
                    "\"deletedDate\":null",
                    "\"deletedDate\":\"2026-01-01T00:00:00.000000Z\"",
                )]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[(r#""secureNote":{"type":0}"#, r#""secureNote":{"type":1}"#)]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"reprompt\":0", "\"reprompt\":1")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"attachments\":null", "\"attachments\":[{\"id\":\"a\"}]")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"collectionIds\":[]", "\"collectionIds\":[\"cid\"]")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"object\":\"cipherDetails\"", "\"object\":\"cipher\"")]),
            ),
            SyncResponseError::UnsupportedState,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[(
                    format!("\"notes\":\"{}\"", envelope()).as_str(),
                    "\"notes\":\"plaintext\"",
                )]),
            ),
            SyncResponseError::InvalidEncryptedNote,
        ),
        (
            sync_body(
                ROUNDTRIP_ACCOUNT,
                &cipher_variant(&[("\"key\":null", "\"key\":\"plaintext\"")]),
            ),
            SyncResponseError::InvalidItemKey,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note).replace(
                r#""email":"roundtrip@deephatch.test""#,
                r#""email":"roundtrip@deephatch.test","email":"roundtrip@deephatch.test""#,
            ),
            SyncResponseError::InvalidResponse,
        ),
        (
            sync_body(ROUNDTRIP_ACCOUNT, &note)
                .replace(r#""object":"sync""#, r#""object":"sync","object":"sync""#),
            SyncResponseError::InvalidResponse,
        ),
    ] {
        assert!(
            matches!(
                exchange_and_sync(&ok_json(&body)),
                Err(SyncTransportError::Rejected(e)) if e == error
            ),
            "expected {error:?} for {body}"
        );
    }
}

#[test]
fn a_duplicate_access_token_is_not_a_usable_bearer() {
    let token = ok_json(&token_body(ROUNDTRIP_ACCOUNT, 615000)).replace(
        "\"access_token\":\"synthetic-placeholder\"",
        "\"access_token\":\"synthetic-placeholder\",\"access_token\":\"synthetic-placeholder\"",
    );
    let result = begin_and_exchange(PRELOGIN, &token, |attempt| {
        attempt.exchange_and_sync(derive_ok)
    });
    assert!(matches!(
        result,
        Err(SyncTransportError::Token(TokenTransportError::Rejected(
            LoginResponseError::InvalidResponse
        )))
    ));
}

#[test]
fn the_missing_user_decryption_key_is_rejected() {
    let body = sync_body(ROUNDTRIP_ACCOUNT, &note_cipher(&envelope(), None)).replace(
        r#""userDecryption":{"masterPasswordUnlock":null,"userKeyId":null},"#,
        "",
    );
    assert!(matches!(
        exchange_and_sync(&ok_json(&body)),
        Err(SyncTransportError::Rejected(
            SyncResponseError::InvalidResponse
        ))
    ));
}
