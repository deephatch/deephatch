//! All requests in this file go to disposable TLS listeners on 127.0.0.1.
use std::{
    io::Read as _,
    time::{Duration, Instant},
};

use deephatch_prelogin::{
    fixture_login::{LoginResponseError, MAX_LOGIN_RESPONSE_BYTES},
    vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT,
};
use zeroize::Zeroizing;

use super::{FixtureOrigin, FixturePasswordAttempt, TokenTransportError};
use crate::{
    TransportError,
    testing::{
        CREDENTIAL_REJECTION, DUMMY, PRELOGIN, accept, bind, certificate, envelope, exchange,
        ok_json, prelogin_reply, response, script, tls_server, token_body,
    },
};

#[test]
fn one_verified_prelogin_drives_one_token_exchange() {
    let unlock = exchange(PRELOGIN, &ok_json(&token_body(ROUNDTRIP_ACCOUNT, 615000)))
        .expect("both fixture requests completed");
    assert_eq!(unlock.salt(), ROUNDTRIP_ACCOUNT);
    assert_eq!(unlock.kdf().parameters().iterations, 615000);
    assert_eq!(unlock.wrapped_user_key(), envelope());
}

#[test]
fn invalid_prelogin_and_unexpected_provenance_never_post_a_token() {
    let cert = certificate("127.0.0.1");
    for (raw, provenance) in [
        (ok_json("{}"), false),
        (
            ok_json(r#"{"salt":"explicit","kdfSettings":{"kdfType":0,"iterations":615000}}"#),
            true,
        ),
    ] {
        let result = script(&cert, &[prelogin_reply(&raw)], |origin| {
            FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes()).and_then(
                |attempt| attempt.exchange(|_, _| panic!("invalid prelogin must not derive")),
            )
        });
        if provenance {
            assert!(matches!(result, Err(TokenTransportError::WrongProvenance)));
        } else {
            assert!(matches!(
                result,
                Err(TokenTransportError::Prelogin(TransportError::Rejected(_)))
            ));
        }
    }
}

#[test]
fn derivation_failure_never_posts_a_token() {
    let cert = certificate("127.0.0.1");
    let result = script(&cert, &[prelogin_reply(&ok_json(PRELOGIN))], |origin| {
        FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())
            .and_then(|attempt| attempt.exchange(|_, _| Err(())))
    });
    assert!(matches!(result, Err(TokenTransportError::DerivationFailed)));
}

#[test]
fn stale_attempt_does_not_derive_or_post_a_token() {
    let cert = certificate("127.0.0.1");
    let result = script(&cert, &[prelogin_reply(&ok_json(PRELOGIN))], |origin| {
        let mut attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
        attempt.expires_at = Instant::now();
        attempt.exchange(|_, _| panic!("stale attempt must not derive"))
    });
    assert!(matches!(result, Err(TokenTransportError::ExpiredAttempt)));
}

#[test]
fn attempt_that_expires_during_derivation_does_not_post_a_token() {
    let cert = certificate("127.0.0.1");
    let result = script(&cert, &[prelogin_reply(&ok_json(PRELOGIN))], |origin| {
        let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
        let expires_at = attempt.expires_at;
        let mut clock = [expires_at - Duration::from_secs(1), expires_at].into_iter();
        attempt.exchange_with_clock(|| clock.next().unwrap(), |_, _| Ok(Zeroizing::new(DUMMY)))
    });
    assert!(matches!(result, Err(TokenTransportError::ExpiredAttempt)));
}

#[test]
fn wrong_trust_and_wrong_ip_identity_never_send_http() {
    let correct_ip = certificate("127.0.0.1");
    let unrelated = certificate("127.0.0.1");
    let wrong_ip = certificate("localhost");
    for (server, trust) in [(&correct_ip, &unrelated), (&wrong_ip, &wrong_ip)] {
        let listener = bind();
        let port = listener.local_addr().unwrap().port();
        std::thread::scope(|scope| {
            let check = scope.spawn(|| {
                let mut tls = accept(&listener, tls_server(server));
                let mut byte = [0];
                assert!(
                    !matches!(tls.read(&mut byte), Ok(1)),
                    "rejected TLS connection sent HTTP"
                );
            });
            let result = FixturePasswordAttempt::begin_at(
                FixtureOrigin::TestPort(port),
                trust.cert.pem().as_bytes(),
            );
            assert!(matches!(
                result,
                Err(TokenTransportError::Prelogin(TransportError::RequestFailed))
            ));
            check.join().unwrap();
        });
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}

#[test]
fn token_redirect_is_not_followed() {
    let canary = bind();
    let headers = format!(
        "Location: https://{}/other\r\nContent-Length: 0\r\n",
        canary.local_addr().unwrap()
    );
    assert!(matches!(
        exchange(PRELOGIN, &response("307 Temporary Redirect", &headers, "")),
        Err(TokenTransportError::UnexpectedStatus)
    ));
    assert_eq!(
        canary.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn recognizes_the_pinned_credential_rejection_only_at_the_token_endpoint() {
    let headers = format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\n",
        CREDENTIAL_REJECTION.len()
    );
    let rejection = response("400 Bad Request", &headers, CREDENTIAL_REJECTION);
    assert!(matches!(
        exchange(PRELOGIN, &rejection),
        Err(TokenTransportError::InvalidFixtureCredentials)
    ));
    let cert = certificate("127.0.0.1");
    let result = script(&cert, &[prelogin_reply(&rejection)], |origin| {
        FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())
    });
    assert!(matches!(
        result,
        Err(TokenTransportError::Prelogin(
            TransportError::UnexpectedStatus
        ))
    ));

    for status in [
        "302 Found",
        "401 Unauthorized",
        "429 Too Many Requests",
        "503 Service Unavailable",
    ] {
        assert!(
            matches!(
                exchange(PRELOGIN, &response(status, &headers, CREDENTIAL_REJECTION)),
                Err(TokenTransportError::UnexpectedStatus)
            ),
            "{status}"
        );
    }
    assert!(matches!(
        exchange(PRELOGIN, &ok_json(CREDENTIAL_REJECTION)),
        Err(TokenTransportError::Rejected(_))
    ));
}

#[test]
fn unrelated_400_responses_do_not_establish_credential_rejection() {
    const MESSAGE: &str = "Username or password is incorrect. Try again";
    let changed_message = |other| CREDENTIAL_REJECTION.replace(MESSAGE, other);
    let cases = [
        ("request validation", changed_message("Scope not supported")),
        (
            "disabled user",
            changed_message("This user has been disabled"),
        ),
        (
            "login rate limit",
            changed_message("Too many login requests"),
        ),
        (
            "MFA required",
            r#"{"error":"invalid_grant","TwoFactorProviders":[0]}"#.into(),
        ),
        ("malformed JSON", "{".into()),
        ("trailing data", format!("{CREDENTIAL_REJECTION} {{}}")),
        ("message only", format!(r#"{{"message":"{MESSAGE}"}}"#)),
        (
            "positional error model",
            CREDENTIAL_REJECTION.replace(
                &format!(r#"{{"message": "{MESSAGE}", "object": "error"}}"#),
                &format!(r#"["{MESSAGE}", "error"]"#),
            ),
        ),
        (
            "conflicting messages",
            CREDENTIAL_REJECTION.replacen(MESSAGE, "Policy violation", 1),
        ),
        (
            "duplicated message",
            CREDENTIAL_REJECTION.replace(
                r#""object": "error""#,
                &format!(r#""object": "error", "message": "{MESSAGE}""#),
            ),
        ),
        (
            "unknown field",
            CREDENTIAL_REJECTION.replace(r#""error": """#, r#""policy": "blocked", "error": """#),
        ),
        (
            "conflicting OAuth error",
            CREDENTIAL_REJECTION.replace(r#""error": """#, r#""error": "invalid_request""#),
        ),
    ];
    for (case, body) in cases {
        assert!(
            matches!(
                exchange(
                    PRELOGIN,
                    &response(
                        "400 Bad Request",
                        "Content-Type: application/json\r\n",
                        &body
                    )
                ),
                Err(TokenTransportError::UnexpectedStatus)
            ),
            "{case}"
        );
    }
}

#[test]
fn token_400_evidence_requires_a_bounded_well_framed_json_body() {
    let json = "Content-Type: application/json\r\n";
    let oversized = format!(
        "{CREDENTIAL_REJECTION}{}",
        " ".repeat(super::MAX_REJECTION_RESPONSE_BYTES + 1 - CREDENTIAL_REJECTION.len())
    );
    for (headers, body, expected) in [
        (
            "Content-Type: text/html\r\n".to_owned(),
            CREDENTIAL_REJECTION.to_owned(),
            TokenTransportError::UnexpectedContentType,
        ),
        (
            format!("{json}Content-Encoding: gzip\r\n"),
            CREDENTIAL_REJECTION.to_owned(),
            TokenTransportError::UnexpectedEncoding,
        ),
        (
            format!(
                "{json}Content-Length: {}\r\n",
                CREDENTIAL_REJECTION.len() + 1
            ),
            CREDENTIAL_REJECTION.to_owned(),
            TokenTransportError::BodyReadFailed,
        ),
        (
            format!(
                "{json}Content-Length: {}\r\nTransfer-Encoding: chunked\r\n",
                CREDENTIAL_REJECTION.len()
            ),
            CREDENTIAL_REJECTION.to_owned(),
            TokenTransportError::BodyReadFailed,
        ),
        (
            format!("{json}Content-Length: {}\r\n", oversized.len()),
            oversized.clone(),
            TokenTransportError::ResponseTooLarge,
        ),
        (
            format!("{json}Transfer-Encoding: chunked\r\n"),
            format!("{:X}\r\n{oversized}\r\n0\r\n\r\n", oversized.len()),
            TokenTransportError::ResponseTooLarge,
        ),
    ] {
        assert!(
            matches!(
                exchange(PRELOGIN, &response("400 Bad Request", &headers, &body)),
                Err(error) if error == expected
            ),
            "{expected:?}"
        );
    }
}

#[test]
fn rejects_wrong_status_media_encoding_and_malformed_json() {
    for (status, headers, error) in [
        (
            "201 Created",
            "Content-Type: application/json\r\n",
            TokenTransportError::UnexpectedStatus,
        ),
        (
            "200 OK",
            "Content-Type: text/html\r\n",
            TokenTransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Type: application/json\r\n",
            TokenTransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Encoding: gzip\r\n",
            TokenTransportError::UnexpectedEncoding,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Encoding: identity\r\nContent-Encoding: identity\r\n",
            TokenTransportError::UnexpectedEncoding,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\n",
            TokenTransportError::Rejected(LoginResponseError::InvalidResponse),
        ),
    ] {
        assert!(
            matches!(exchange(PRELOGIN, &response(status, headers, "{")), Err(e) if e == error)
        );
    }
}

#[test]
fn enforces_token_body_cap_for_fixed_and_chunked_responses() {
    let mut exact = token_body(ROUNDTRIP_ACCOUNT, 615000);
    exact.extend(std::iter::repeat_n(
        ' ',
        MAX_LOGIN_RESPONSE_BYTES - exact.len(),
    ));
    for (length, body) in [
        (exact.len(), exact.clone()),
        (exact.len() + 1, format!("{exact} ")),
    ] {
        for raw in [
            ok_json(&body),
            response(
                "200 OK",
                "Content-Type: application/json\r\nTransfer-Encoding: chunked\r\n",
                &format!("{length:X}\r\n{body}\r\n0\r\n\r\n"),
            ),
        ] {
            let result = exchange(PRELOGIN, &raw);
            if length == MAX_LOGIN_RESPONSE_BYTES {
                assert!(result.is_ok());
            } else {
                assert!(matches!(result, Err(TokenTransportError::ResponseTooLarge)));
            }
        }
    }
}

#[test]
fn rejects_truncated_body_oversized_headers_and_mixed_framing() {
    let truncated = response(
        "200 OK",
        "Content-Type: application/json\r\nContent-Length: 20\r\n",
        "{}",
    );
    assert!(matches!(
        exchange(PRELOGIN, &truncated),
        Err(TokenTransportError::BodyReadFailed)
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
        exchange(PRELOGIN, &oversized),
        Err(TokenTransportError::RequestFailed)
    ));
    let mixed = response(
        "200 OK",
        "Content-Type: application/json\r\nContent-Length: 2\r\nTransfer-Encoding: chunked\r\n",
        "2\r\n{}\r\n0\r\n\r\n",
    );
    assert!(matches!(
        exchange(PRELOGIN, &mixed),
        Err(TokenTransportError::BodyReadFailed | TokenTransportError::RequestFailed)
    ));
}

#[test]
fn rejects_a_token_reply_that_disagrees_with_its_prelogin() {
    for (salt, iterations) in [
        (ROUNDTRIP_ACCOUNT.to_ascii_uppercase(), 615000),
        (ROUNDTRIP_ACCOUNT.to_owned(), 615001),
    ] {
        assert!(matches!(
            exchange(PRELOGIN, &ok_json(&token_body(&salt, iterations))),
            Err(TokenTransportError::Rejected(
                LoginResponseError::PreloginMismatch
            ))
        ));
    }
}
