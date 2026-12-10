//! Native prelogin transport for the single synthetic Vaultwarden fixture.
//! Not linked into the desktop preview. Not a sign-in or general network API.

use std::{io::Read, sync::Arc, time::Duration};

use deephatch_prelogin::{
    MAX_PRELOGIN_BYTES, PasswordPrelogin, PreloginError,
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};
use ureq::{
    Agent,
    http::{HeaderName, HeaderValue, StatusCode, header},
    tls::{PemItem, RootCerts, TlsConfig, parse_pem},
};

pub const MAX_FIXTURE_CA_BYTES: usize = 16 * 1024;
const MAX_RESPONSE_HEADERS: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// No response text, URL, identifiers, or lower-level errors are retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportError {
    InvalidFixtureCa,
    RequestFailed,
    UnexpectedStatus,
    UnexpectedContentType,
    UnexpectedEncoding,
    ResponseTooLarge,
    BodyReadFailed,
    Rejected(PreloginError),
}

/// Fetch only password-prelogin metadata for the fixed synthetic account at
/// the fixed fixture endpoint. The caller supplies the fixture's public CA
/// PEM, not a private key. This blocking operation must not run on a UI thread.
pub fn fetch_fixture_prelogin(fixture_ca_pem: &[u8]) -> Result<PasswordPrelogin, TransportError> {
    fetch_at(FixtureEndpoint::Standing, fixture_ca_pem, REQUEST_TIMEOUT)
}

// The shipped library has no alternate endpoint. Only the test build can
// select a disposable port on the same loopback address and request path.
enum FixtureEndpoint {
    Standing,
    #[cfg(test)]
    TestPort(u16),
}

impl FixtureEndpoint {
    fn url(&self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Standing => PASSWORD_PRELOGIN_URL.into(),
            #[cfg(test)]
            Self::TestPort(port) => {
                format!("https://127.0.0.1:{port}/identity/accounts/prelogin/password").into()
            }
        }
    }
}

fn fetch_at(
    endpoint: FixtureEndpoint,
    fixture_ca_pem: &[u8],
    timeout: Duration,
) -> Result<PasswordPrelogin, TransportError> {
    if fixture_ca_pem.len() > MAX_FIXTURE_CA_BYTES {
        return Err(TransportError::InvalidFixtureCa);
    }
    let mut items = parse_pem(fixture_ca_pem);
    let Some(Ok(PemItem::Certificate(cert))) = items.next() else {
        return Err(TransportError::InvalidFixtureCa);
    };
    if items.next().is_some() {
        return Err(TransportError::InvalidFixtureCa);
    }
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::new_with_certs(&[cert]))
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .build();
    let agent: Agent = Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .proxy(None)
        // The pinned ureq returns the first response without following a
        // redirect at a zero limit. The status check below then rejects it.
        .max_redirects(0)
        .http_status_as_error(false)
        .max_response_header_size(MAX_RESPONSE_HEADERS)
        .input_buffer_size(MAX_RESPONSE_HEADERS)
        .timeout_global(Some(timeout))
        .build()
        .into();
    // ROUNDTRIP_ACCOUNT is a compile-time synthetic identity, not user data.
    let request = format!(r#"{{"email":"{ROUNDTRIP_ACCOUNT}"}}"#);
    let mut response = agent
        .post(endpoint.url().as_ref())
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json")
        .header(header::ACCEPT_ENCODING, "identity")
        .header(header::CONNECTION, "close")
        .send(request.as_bytes())
        .map_err(|_| TransportError::RequestFailed)?;
    if response.status() != StatusCode::OK {
        return Err(TransportError::UnexpectedStatus);
    }
    let headers = response.headers();
    let single = |name: HeaderName| -> Result<Option<&HeaderValue>, ()> {
        let mut values = headers.get_all(name).iter();
        let first = values.next();
        if values.next().is_some() {
            Err(())
        } else {
            Ok(first)
        }
    };
    let json = single(header::CONTENT_TYPE)
        .ok()
        .flatten()
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(TransportError::UnexpectedContentType);
    }
    match single(header::CONTENT_ENCODING) {
        Ok(None) => (),
        Ok(Some(h)) if h.to_str().is_ok_and(|s| s.eq_ignore_ascii_case("identity")) => (),
        _ => return Err(TransportError::UnexpectedEncoding),
    }
    let cap = MAX_PRELOGIN_BYTES as u64;
    let declared = match single(header::CONTENT_LENGTH) {
        Ok(None) => None,
        Ok(Some(h)) => Some(
            h.to_str()
                .ok()
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or(TransportError::BodyReadFailed)?,
        ),
        Err(()) => return Err(TransportError::BodyReadFailed),
    };
    if declared.is_some() && headers.contains_key(header::TRANSFER_ENCODING) {
        return Err(TransportError::BodyReadFailed);
    }
    if declared.is_some_and(|len| len > cap) {
        return Err(TransportError::ResponseTooLarge);
    }
    let mut bytes = Vec::with_capacity(MAX_PRELOGIN_BYTES + 1);
    response
        .body_mut()
        .as_reader()
        .take(cap + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| TransportError::BodyReadFailed)?;
    if bytes.len() > MAX_PRELOGIN_BYTES {
        return Err(TransportError::ResponseTooLarge);
    }
    // Redirects are disabled, so the verified production request is the
    // canonical fixture origin above. Private tests substitute only the port
    // to exercise this transport without touching the standing fixture.
    decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, &bytes)
        .map_err(TransportError::Rejected)
}

#[cfg(test)]
mod tests;
