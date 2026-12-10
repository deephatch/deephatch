use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use deephatch_prelogin::{MAX_PRELOGIN_BYTES, PasswordPrelogin, PreloginError, SaltSource};
use rcgen::{CertifiedKey, KeyPair, generate_simple_self_signed};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};

use super::{FixtureEndpoint, TransportError, fetch_at, fetch_fixture_prelogin};

const VALID: &str =
    r#"{"salt":null,"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4}}"#;
const BAD_KDF: &str =
    r#"{"salt":null,"kdfSettings":{"kdfType":1,"iterations":1,"memory":32,"parallelism":4}}"#;
const SYNTHETIC_REQUEST: &str = r#"{"email":"roundtrip@deephatch.test"}"#;

fn certificate(name: &str) -> CertifiedKey<KeyPair> {
    generate_simple_self_signed(vec![name.to_owned()]).unwrap()
}

fn exchange(
    server_cert: &CertifiedKey<KeyPair>,
    trusted_pem: &str,
    reply: impl FnOnce(&mut StreamOwned<ServerConnection, TcpStream>) + Send,
) -> Result<PasswordPrelogin, TransportError> {
    exchange_with_timeout(server_cert, trusted_pem, Duration::from_secs(5), reply)
}

fn exchange_with_timeout(
    server_cert: &CertifiedKey<KeyPair>,
    trusted_pem: &str,
    timeout: Duration,
    reply: impl FnOnce(&mut StreamOwned<ServerConnection, TcpStream>) + Send,
) -> Result<PasswordPrelogin, TransportError> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = FixtureEndpoint::TestPort(listener.local_addr().unwrap().port());
    listener.set_nonblocking(true).unwrap();
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(
            vec![server_cert.cert.der().clone()],
            PrivatePkcs8KeyDer::from(server_cert.signing_key.serialize_der()).into(),
        )
        .unwrap();
    thread::scope(|scope| {
        let handle = scope.spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(6);
            let tcp = loop {
                match listener.accept() {
                    Ok((tcp, _)) => break tcp,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "fixture client did not connect");
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("local listener failed: {error}"),
                }
            };
            tcp.set_nonblocking(false).unwrap();
            tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            tcp.set_write_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut tls = StreamOwned::new(ServerConnection::new(Arc::new(config)).unwrap(), tcp);
            let mut request = BufReader::new(&mut tls);
            let mut line = String::new();
            if request.read_line(&mut line).is_err() || line.is_empty() {
                return; // Expected for untrusted or wrong-identity certificates.
            }
            assert_eq!(
                line,
                "POST /identity/accounts/prelogin/password HTTP/1.1\r\n"
            );
            loop {
                line.clear();
                assert!(request.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = [0; SYNTHETIC_REQUEST.len()];
            std::io::Read::read_exact(&mut request, &mut body).unwrap();
            assert_eq!(body, SYNTHETIC_REQUEST.as_bytes());
            reply(&mut tls);
            tls.conn.send_close_notify();
            let _ = tls.flush();
        });
        let result = fetch_at(endpoint, trusted_pem.as_bytes(), timeout);
        handle.join().unwrap();
        result
    })
}

fn reply_with(status: &str, headers: &str, body: &str) -> String {
    format!("HTTP/1.1 {status}\r\nConnection: close\r\n{headers}\r\n{body}")
}

fn local_reply(raw: &str) -> Result<PasswordPrelogin, TransportError> {
    let server = certificate("127.0.0.1");
    exchange(&server, &server.cert.pem(), |tls| {
        let _ = tls.write_all(raw.as_bytes());
    })
}

#[test]
fn accepts_verified_https_and_preserves_decoder_provenance() {
    let raw = reply_with(
        "200 OK",
        &format!(
            "Content-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n",
            VALID.len()
        ),
        VALID,
    );
    let validated = local_reply(&raw).expect("verified fixture prelogin");
    assert_eq!(
        validated.salt_source(),
        SaltSource::VaultwardenLoopbackAccount
    );
}

#[test]
fn rejects_invalid_or_multiple_trust_anchors_without_dialing() {
    for pem in [Vec::new(), vec![b'a'; 16_385]] {
        assert!(matches!(
            fetch_fixture_prelogin(&pem),
            Err(TransportError::InvalidFixtureCa)
        ));
    }
    let cert = certificate("127.0.0.1").cert.pem().repeat(2);
    assert!(matches!(
        fetch_fixture_prelogin(cert.as_bytes()),
        Err(TransportError::InvalidFixtureCa)
    ));
}

#[test]
fn rejects_untrusted_chain_and_wrong_endpoint_identity() {
    let correct_name = certificate("127.0.0.1");
    let unrelated = certificate("127.0.0.1");
    let wrong_name = certificate("localhost");
    assert!(matches!(
        exchange(&correct_name, &unrelated.cert.pem(), |_| panic!(
            "untrusted TLS sent HTTP"
        )),
        Err(TransportError::RequestFailed)
    ));
    assert!(matches!(
        exchange(&wrong_name, &wrong_name.cert.pem(), |_| panic!(
            "wrong identity sent HTTP"
        )),
        Err(TransportError::RequestFailed)
    ));
}

#[test]
fn does_not_follow_redirect_even_to_a_loopback_listener() {
    let canary = TcpListener::bind("127.0.0.1:0").unwrap();
    canary.set_nonblocking(true).unwrap();
    let header = format!(
        "Location: https://{}/other\r\nContent-Length: 0\r\n",
        canary.local_addr().unwrap()
    );
    let raw = reply_with("307 Temporary Redirect", &header, "");
    assert!(matches!(
        local_reply(&raw),
        Err(TransportError::UnexpectedStatus)
    ));
    assert_eq!(
        canary.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn rejects_non_200_and_unexpected_media_or_encoding() {
    for (status, headers, error) in [
        (
            "201 Created",
            "Content-Type: application/json\r\n",
            TransportError::UnexpectedStatus,
        ),
        (
            "400 Bad Request",
            "Content-Type: application/json\r\n",
            TransportError::UnexpectedStatus,
        ),
        ("200 OK", "", TransportError::UnexpectedContentType),
        (
            "200 OK",
            "Content-Type: text/html\r\n",
            TransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Type: application/json\r\n",
            TransportError::UnexpectedContentType,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Encoding: gzip\r\n",
            TransportError::UnexpectedEncoding,
        ),
        (
            "200 OK",
            "Content-Type: application/json\r\nContent-Encoding: identity\r\nContent-Encoding: identity\r\n",
            TransportError::UnexpectedEncoding,
        ),
    ] {
        let raw = reply_with(status, headers, VALID);
        assert!(matches!(local_reply(&raw), Err(actual) if actual == error));
    }
}

#[test]
fn accepts_exact_cap_but_rejects_oversize_with_or_without_declared_length() {
    for chunked in [false, true] {
        for length in [MAX_PRELOGIN_BYTES, MAX_PRELOGIN_BYTES + 1] {
            let mut body = VALID.to_owned();
            body.extend(std::iter::repeat_n(' ', length - body.len()));
            let raw = if chunked {
                reply_with(
                    "200 OK",
                    "Content-Type: application/json\r\nTransfer-Encoding: chunked\r\n",
                    &format!("{length:X}\r\n{body}\r\n0\r\n\r\n"),
                )
            } else {
                reply_with(
                    "200 OK",
                    &format!("Content-Type: application/json\r\nContent-Length: {length}\r\n"),
                    &body,
                )
            };
            let result = local_reply(&raw);
            if length == MAX_PRELOGIN_BYTES {
                assert!(result.is_ok(), "exact cap is valid");
            } else {
                assert!(matches!(result, Err(TransportError::ResponseTooLarge)));
            }
        }
    }
}

#[test]
fn rejects_incomplete_body_and_leaves_kdf_rejection_to_the_decoder() {
    let incomplete = reply_with(
        "200 OK",
        &format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            VALID.len() + 1
        ),
        VALID,
    );
    assert!(matches!(
        local_reply(&incomplete),
        Err(TransportError::BodyReadFailed)
    ));
    let valid_json = reply_with("200 OK", "Content-Type: application/json\r\n", BAD_KDF);
    assert!(matches!(
        local_reply(&valid_json),
        Err(TransportError::Rejected(PreloginError::RejectedKdf(_)))
    ));
}

#[test]
fn rejects_stream_oversize_before_the_server_finishes_the_body() {
    let cert = certificate("127.0.0.1");
    let result = exchange_with_timeout(&cert, &cert.cert.pem(), Duration::from_secs(1), |tls| {
        // One extra byte already proves the response is too big. The server
        // deliberately stops before completing the chunk or ending the body.
        let raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:X}\r\n{}",
            MAX_PRELOGIN_BYTES + 2,
            " ".repeat(MAX_PRELOGIN_BYTES + 1)
        );
        let _ = tls.write_all(raw.as_bytes());
        let _ = tls.flush();
        thread::sleep(Duration::from_millis(1500));
    });
    assert!(matches!(result, Err(TransportError::ResponseTooLarge)));
}

#[test]
fn rejects_conflicting_length_and_transfer_framing() {
    let headers = format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\nTransfer-Encoding: chunked\r\n",
        VALID.len()
    );
    let raw = reply_with(
        "200 OK",
        &headers,
        &format!("{:X}\r\n{VALID}\r\n0\r\n\r\n", VALID.len()),
    );
    assert!(matches!(
        local_reply(&raw),
        Err(TransportError::BodyReadFailed | TransportError::RequestFailed)
    ));
}

#[test]
fn total_deadline_covers_a_stalled_body() {
    let cert = certificate("127.0.0.1");
    let started = Instant::now();
    let result = exchange_with_timeout(&cert, &cert.cert.pem(), Duration::from_secs(1), |tls| {
        let prefix = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            VALID.len()
        );
        let _ = tls.write_all(prefix.as_bytes());
        let _ = tls.flush();
        thread::sleep(Duration::from_millis(1500));
        let _ = tls.write_all(VALID.as_bytes());
    });
    assert!(matches!(result, Err(TransportError::BodyReadFailed)));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn rejects_response_headers_larger_than_the_configured_limit() {
    let header = format!(
        "Content-Type: application/json\r\nX-Extra: {}\r\n",
        "a".repeat(16_384)
    );
    let raw = reply_with("200 OK", &header, VALID);
    assert!(matches!(
        local_reply(&raw),
        Err(TransportError::RequestFailed)
    ));
}
