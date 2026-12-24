//! Disposable loopback TLS harness shared by the fixture transport tests.
//! All requests here go to throwaway listeners on 127.0.0.1; nothing contacts
//! the standing fixture or any real deployment. Some helpers serve only one
//! of the feature-gated test modules.
#![allow(dead_code)]
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use deephatch_prelogin::{
    fixture_login::FixtureUnlock, vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT,
};
use rcgen::{CertifiedKey, KeyPair, generate_simple_self_signed};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use zeroize::Zeroizing;

use crate::token::{FixtureOrigin, FixturePasswordAttempt, TokenTransportError};

pub(crate) const PRELOGIN_PATH: &str = "/identity/accounts/prelogin/password";
pub(crate) const TOKEN_PATH: &str = "/identity/connect/token";
pub(crate) const PRELOGIN_BODY: &str = r#"{"email":"roundtrip@deephatch.test"}"#;
pub(crate) const PRELOGIN: &str =
    r#"{"salt":null,"kdfSettings":{"kdfType":0,"iterations":615000}}"#;
pub(crate) const DUMMY: [u8; 32] = [0xfb; 32];
pub(crate) const CREDENTIAL_REJECTION: &str = r#"{
    "message": "Username or password is incorrect. Try again",
    "validationErrors": {"": ["Username or password is incorrect. Try again"]},
    "errorModel": {"message": "Username or password is incorrect. Try again", "object": "error"},
    "error": "",
    "error_description": "",
    "exceptionMessage": null,
    "exceptionStackTrace": null,
    "innerExceptionMessage": null,
    "object": "error"
}"#;

pub(crate) fn certificate(name: &str) -> CertifiedKey<KeyPair> {
    generate_simple_self_signed(vec![name.to_owned()]).unwrap()
}

pub(crate) fn envelope() -> String {
    format!(
        "2.{}|{}|{}",
        STANDARD.encode([0; 16]),
        STANDARD.encode([0; 16]),
        STANDARD.encode([0; 32])
    )
}

pub(crate) fn token_body(salt: &str, iterations: u32) -> String {
    token_body_with(salt, iterations, "synthetic-placeholder")
}

pub(crate) fn token_body_with(salt: &str, iterations: u32, access_token: &str) -> String {
    let key = envelope();
    format!(
        r#"{{"access_token":"{access_token}","refresh_token":"synthetic-placeholder","expires_in":7199,"token_type":"Bearer","scope":"api offline_access","ForcePasswordReset":false,"MasterPasswordPolicy":{{"Object":"masterPasswordPolicy"}},"PrivateKey":null,"AccountKeys":null,"Key":"{key}","Kdf":0,"KdfIterations":{iterations},"KdfMemory":null,"KdfParallelism":null,"UserDecryptionOptions":{{"HasMasterPassword":true,"Object":"userDecryptionOptions","MasterPasswordUnlock":{{"Kdf":{{"KdfType":0,"Iterations":{iterations},"Memory":null,"Parallelism":null}},"Salt":"{salt}","MasterKeyWrappedUserKey":"{key}"}}}}}}"#
    )
}

pub(crate) fn response(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n{body}")
}

pub(crate) fn ok_json(body: &str) -> String {
    response(
        "200 OK",
        &format!(
            "Content-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n",
            body.len()
        ),
        body,
    )
}

/// One scripted request/response round. A `Some` content-type or
/// authorization must appear exactly once with that exact text; a `None` must
/// be absent. The request body must match exactly.
pub(crate) struct Reply<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub content_type: Option<&'a str>,
    pub authorization: Option<&'a str>,
    pub body: &'a str,
    pub raw: &'a str,
}

impl<'a> Reply<'a> {
    pub(crate) fn post(path: &'a str, content_type: &'a str, body: &'a str, raw: &'a str) -> Self {
        Self {
            method: "POST",
            path,
            content_type: Some(content_type),
            authorization: None,
            body,
            raw,
        }
    }

    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    pub(crate) fn get(path: &'a str, authorization: &'a str, body: &'a str, raw: &'a str) -> Self {
        Self {
            method: "GET",
            path,
            content_type: None,
            authorization: Some(authorization),
            body,
            raw,
        }
    }
}

pub(crate) fn expected_form() -> &'static str {
    static FORM: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FORM.get_or_init(|| {
        let hash = STANDARD
            .encode(DUMMY)
            .replace('+', "%2B")
            .replace('/', "%2F")
            .replace('=', "%3D");
        format!(
            "grant_type=password&username=roundtrip%40deephatch.test&password={hash}&scope=api%20offline_access&client_id=desktop&deviceIdentifier=00000000-0000-0000-0000-000000000000&deviceName=deephatch-fixture&deviceType=7"
        )
    })
}

pub(crate) fn tls_server(cert: &CertifiedKey<KeyPair>) -> Arc<ServerConfig> {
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

pub(crate) fn bind() -> TcpListener {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

pub(crate) fn accept(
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

/// Serve exactly `replies` requests, asserting each request's method, path,
/// content-type, authorization header, and body, then require that no further
/// connection is attempted (no retry, no extra request).
pub(crate) fn script<R>(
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
                assert_eq!(
                    line,
                    format!("{} {} HTTP/1.1\r\n", reply.method, reply.path)
                );
                let mut found_media = false;
                let mut found_authorization = false;
                loop {
                    line.clear();
                    assert_ne!(reader.read_line(&mut line).unwrap(), 0);
                    if line == "\r\n" {
                        break;
                    }
                    match line.split_once(':') {
                        Some((name, value)) if name.eq_ignore_ascii_case("content-type") => {
                            assert_eq!(Some(value.trim()), reply.content_type);
                            assert!(!found_media);
                            found_media = true;
                        }
                        Some((name, value)) if name.eq_ignore_ascii_case("authorization") => {
                            assert_eq!(Some(value.trim()), reply.authorization);
                            assert!(!found_authorization);
                            found_authorization = true;
                        }
                        _ => {}
                    }
                }
                assert_eq!(found_media, reply.content_type.is_some());
                assert_eq!(found_authorization, reply.authorization.is_some());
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

pub(crate) fn prelogin_reply(raw: &str) -> Reply<'_> {
    Reply::post(PRELOGIN_PATH, "application/json", PRELOGIN_BODY, raw)
}

pub(crate) fn token_reply(raw: &str) -> Reply<'_> {
    Reply::post(
        TOKEN_PATH,
        "application/x-www-form-urlencoded",
        expected_form(),
        raw,
    )
}

/// Minimal positive flow: one prelogin and one token exchange with the fixed
/// dummy derived value, returning whatever the client closure returns.
pub(crate) fn begin_and_exchange<T, E: From<TokenTransportError>>(
    prelogin_wire: &str,
    raw_token: &str,
    after: impl FnOnce(FixturePasswordAttempt) -> Result<T, E>,
) -> Result<T, E> {
    let cert = certificate("127.0.0.1");
    script(
        &cert,
        &[
            prelogin_reply(&ok_json(prelogin_wire)),
            token_reply(raw_token),
        ],
        |origin| {
            let attempt = FixturePasswordAttempt::begin_at(origin, cert.cert.pem().as_bytes())?;
            after(attempt)
        },
    )
}

/// The standard token exchange used by the token transport tests.
pub(crate) fn exchange(
    prelogin_wire: &str,
    raw_token: &str,
) -> Result<FixtureUnlock, TokenTransportError> {
    begin_and_exchange(prelogin_wire, raw_token, |attempt| {
        attempt.exchange(|params, salt| {
            assert_eq!(params, (0, 615000, None, None));
            assert_eq!(salt, ROUNDTRIP_ACCOUNT);
            Ok(Zeroizing::new(DUMMY))
        })
    })
}
