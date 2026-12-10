//! All requests in this file go to disposable TLS listeners on 127.0.0.1.
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use deephatch_prelogin::{
    fixture_login::{FixtureUnlock, LoginResponseError, MAX_LOGIN_RESPONSE_BYTES},
    vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT,
};
use rcgen::{CertifiedKey, KeyPair, generate_simple_self_signed};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use zeroize::Zeroizing;

use super::{FixtureOrigin, FixturePasswordAttempt, TokenTransportError, TransportError};

const PRELOGIN_PATH: &str = "/identity/accounts/prelogin/password";
const TOKEN_PATH: &str = "/identity/connect/token";
const PRELOGIN_BODY: &str = r#"{"email":"roundtrip@deephatch.test"}"#;
const PRELOGIN: &str = r#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#;
const DUMMY: [u8; 32] = [0xfb; 32];

fn certificate(name: &str) -> CertifiedKey<KeyPair> {
    generate_simple_self_signed(vec![name.to_owned()]).unwrap()
}

fn envelope() -> String {
    format!(
        "2.{}|{}|{}",
        STANDARD.encode([0; 16]),
        STANDARD.encode([0; 16]),
        STANDARD.encode([0; 32])
    )
}

fn token_body(salt: &str, iterations: u32) -> String {
    let key = envelope();
    format!(
        r#"{{"access_token":"synthetic-placeholder","refresh_token":"synthetic-placeholder","expires_in":7199,"token_type":"Bearer","scope":"api offline_access","ForcePasswordReset":false,"MasterPasswordPolicy":{{"Object":"masterPasswordPolicy"}},"PrivateKey":null,"AccountKeys":null,"Key":"{key}","Kdf":0,"KdfIterations":{iterations},"KdfMemory":null,"KdfParallelism":null,"UserDecryptionOptions":{{"HasMasterPassword":true,"Object":"userDecryptionOptions","MasterPasswordUnlock":{{"Kdf":{{"KdfType":0,"Iterations":{iterations},"Memory":null,"Parallelism":null}},"Salt":"{salt}","MasterKeyWrappedUserKey":"{key}"}}}}}}"#
    )
}

fn response(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n{body}")
}

fn ok_json(body: &str) -> String {
    response(
        "200 OK",
        &format!(
            "Content-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n",
            body.len()
        ),
        body,
    )
}

struct Reply<'a> {
    path: &'a str,
    content_type: &'a str,
    body: &'a str,
    raw: &'a str,
}

fn expected_form() -> String {
    let hash = STANDARD
        .encode(DUMMY)
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    format!(
        "grant_type=password&username=roundtrip%40deephatch.test&password={hash}&scope=api%20offline_access&client_id=desktop&deviceIdentifier=00000000-0000-0000-0000-000000000000&deviceName=deephatch-fixture&deviceType=7"
    )
}

fn tls_server(cert: &CertifiedKey<KeyPair>) -> Arc<ServerConfig> {
    Arc::new(
        ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.cert.der().clone()],
                PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()).into(),
            )
            .unwrap(),
    )
}

fn bind() -> TcpListener {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

fn accept(
    listener: &TcpListener,
    config: Arc<ServerConfig>,
) -> StreamOwned<ServerConnection, TcpStream> {
    let deadline = Instant::now() + Duration::from_secs(6);
    let tcp = loop {
        match listener.accept() {
            Ok((tcp, _)) => break tcp,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "expected fixture connection was not made"
                );
                thread::sleep(Duration::from_millis(5));
            }
            Err(e) => panic!("test listener failed: {e}"),
        }
    };
    tcp.set_nonblocking(false).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    tcp.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
    StreamOwned::new(ServerConnection::new(config).unwrap(), tcp)
}

fn script<R>(
    cert: &CertifiedKey<KeyPair>,
    replies: &[Reply<'_>],
    client: impl FnOnce(FixtureOrigin) -> R,
) -> R {
    let listener = bind();
    let port = listener.local_addr().unwrap().port();
    let config = tls_server(cert);
    let result = thread::scope(|s| {
        let task = s.spawn(|| {
            for reply in replies {
                let mut tls = accept(&listener, Arc::clone(&config));
                let mut reader = BufReader::new(&mut tls);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert_eq!(line, format!("POST {} HTTP/1.1\r\n", reply.path));
                let mut found_media = false;
                loop {
                    line.clear();
                    assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    match line.split_once(':') {
                        Some((name, value)) if name.eq_ignore_ascii_case("content-type") => {
                            assert!(!found_media);
                            assert_eq!(value.trim(), reply.content_type);
                            found_media = true;
                        }
                        _ => {}
                    }
                }
                assert!(found_media);
                let mut body = vec![0; reply.body.len()];
                reader.read_exact(&mut body).unwrap();
                assert_eq!(body, reply.body.as_bytes());
                let _ = tls.write_all(reply.raw.as_bytes());
                tls.conn.send_close_notify();
                let _ = tls.flush();
            }
        });
        let result = client(FixtureOrigin::TestPort(port));
        task.join().unwrap();
        result
    });
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "unexpected extra request or retry"
    );
    result
}

fn prelogin_reply(raw: &str) -> Reply<'_> {
    Reply {
        path: PRELOGIN_PATH,
        content_type: "application/json",
        body: PRELOGIN_BODY,
        raw,
    }
}

fn exchange(prelogin_wire: &str, raw_token: &str) -> Result<FixtureUnlock, TokenTransportError> {
    let cert = certificate("127.0.0.1");
    script(
        &cert,
        &[
            prelogin_reply(&ok_json(prelogin_wire)),
            Reply {
                path: TOKEN_PATH,
                content_type: "application/x-www-form-urlencoded",
                body: &expected_form(),
                raw: raw_token,
            },
        ],
        |origin| {
            let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
            attempt.exchange(|params, salt| {
                assert_eq!(params, (0, 615000, None, None));
                assert_eq!(salt, ROUNDTRIP_ACCOUNT);
                Ok(Zeroizing::new(DUMMY))
            })
        },
    )
}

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
        thread::scope(|scope| {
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
