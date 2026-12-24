//! Native prelogin transport for pinned synthetic Vaultwarden fixtures.
//! Not linked into the desktop preview. Not a sign-in or general network API.

use std::{io::Read, sync::Arc, time::Duration};

#[cfg(feature = "vaultwarden-loopback-token-fixture")]
use deephatch_prelogin::fixture_login::PASSWORD_TOKEN_URL;
use deephatch_prelogin::{
    MAX_PRELOGIN_BYTES, PasswordPrelogin, PreloginError,
    vaultwarden_loopback_fixture::{
        PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, decode_fixture_prelogin,
    },
};
use ureq::{
    Agent,
    http::{HeaderName, HeaderValue, StatusCode, header},
    tls::{Certificate, PemItem, RootCerts, TlsConfig, parse_pem},
};

#[cfg(all(test, feature = "vaultwarden-loopback-token-fixture"))]
mod testing;

pub const MAX_FIXTURE_CA_BYTES: usize = 16 * 1024;
const MAX_RESPONSE_HEADERS: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Categorized transport failures only: no response text, URL, identifiers, or
/// lower-level errors are retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum HttpTransportError {
    RequestFailed,
    UnexpectedStatus,
    UnexpectedContentType,
    UnexpectedEncoding,
    ResponseTooLarge,
    BodyReadFailed,
}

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

impl From<HttpTransportError> for TransportError {
    fn from(error: HttpTransportError) -> Self {
        match error {
            HttpTransportError::RequestFailed => Self::RequestFailed,
            HttpTransportError::UnexpectedStatus => Self::UnexpectedStatus,
            HttpTransportError::UnexpectedContentType => Self::UnexpectedContentType,
            HttpTransportError::UnexpectedEncoding => Self::UnexpectedEncoding,
            HttpTransportError::ResponseTooLarge => Self::ResponseTooLarge,
            HttpTransportError::BodyReadFailed => Self::BodyReadFailed,
        }
    }
}

/// Fetch only password-prelogin metadata for the fixed synthetic account at
/// the fixed fixture endpoint. The caller supplies the fixture's public CA
/// PEM, not a private key. This blocking operation must not run on a UI thread.
pub fn fetch_fixture_prelogin(fixture_ca_pem: &[u8]) -> Result<PasswordPrelogin, TransportError> {
    let trust = parse_single_ca(fixture_ca_pem)?;
    fetch_prelogin(FixtureEndpoint::Standing, &trust, REQUEST_TIMEOUT)
}

/// Test-only re-entry point mirroring `fetch_fixture_prelogin` at a
/// disposable loopback port; the shipped path never sees an alternate endpoint.
#[cfg(test)]
fn fetch_at(
    endpoint: FixtureEndpoint,
    fixture_ca_pem: &[u8],
    timeout: Duration,
) -> Result<PasswordPrelogin, TransportError> {
    let trust = parse_single_ca(fixture_ca_pem)?;
    fetch_prelogin(endpoint, &trust, timeout)
}

fn fetch_prelogin(
    endpoint: FixtureEndpoint,
    trust: &Certificate<'static>,
    timeout: Duration,
) -> Result<PasswordPrelogin, TransportError> {
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    let multi = matches!(endpoint, FixtureEndpoint::MultiPrelogin);
    let mut bytes = Vec::with_capacity(MAX_PRELOGIN_BYTES + 1);
    bounded_exchange(
        ExchangePlan {
            endpoint,
            trust,
            method: PlanMethod::Post,
            body: prelogin_request_body().as_bytes(),
            content_type: "application/json",
            cap: MAX_PRELOGIN_BYTES,
            timeout,
        },
        &mut bytes,
    )?;
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    if multi {
        use deephatch_prelogin::vaultwarden_loopback_fixture::{
            MULTI_PRELOGIN_URL, decode_multi_prelogin,
        };
        return decode_multi_prelogin(MULTI_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, &bytes)
            .map_err(TransportError::Rejected);
    }
    decode_fixture_prelogin(PASSWORD_PRELOGIN_URL, ROUNDTRIP_ACCOUNT, &bytes)
        .map_err(TransportError::Rejected)
}

fn prelogin_request_body() -> String {
    // ROUNDTRIP_ACCOUNT is a compile-time synthetic identity, not user data.
    format!(r#"{{"email":"{ROUNDTRIP_ACCOUNT}"}}"#)
}

/// Parse exactly one bounded certificate. Anything else is rejected offline.
fn parse_single_ca(fixture_ca_pem: &[u8]) -> Result<Certificate<'static>, TransportError> {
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
    Ok(cert)
}

// Only tests can supply arbitrary ports. The two synthetic fixtures have
// separate, fixed routes, including for the null-salt compatibility path.
enum FixtureEndpoint {
    Standing,
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    MultiPrelogin,
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    MultiToken,
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    MultiSync,
    #[cfg(feature = "vaultwarden-loopback-token-fixture")]
    Token,
    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    Sync,
    #[cfg(all(test, feature = "vaultwarden-loopback-token-fixture"))]
    TokenPort(u16),
    #[cfg(all(test, feature = "vaultwarden-loopback-sync-fixture"))]
    SyncPort(u16),
    #[cfg(test)]
    TestPort(u16),
}

impl FixtureEndpoint {
    fn response_cap(&self, status: StatusCode, success_cap: usize) -> Option<usize> {
        match (status, self) {
            (StatusCode::OK, _) => Some(success_cap),
            #[cfg(feature = "vaultwarden-loopback-token-fixture")]
            (StatusCode::BAD_REQUEST, Self::Token) => Some(token::MAX_REJECTION_RESPONSE_BYTES),
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            (StatusCode::BAD_REQUEST, Self::MultiToken) => {
                Some(token::MAX_REJECTION_RESPONSE_BYTES)
            }
            #[cfg(all(test, feature = "vaultwarden-loopback-token-fixture"))]
            (StatusCode::BAD_REQUEST, Self::TokenPort(_)) => {
                Some(token::MAX_REJECTION_RESPONSE_BYTES)
            }
            _ => None,
        }
    }

    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    fn is_sync(&self) -> bool {
        match self {
            Self::Sync => true,
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::MultiSync => true,
            #[cfg(test)]
            Self::SyncPort(_) => true,
            _ => false,
        }
    }

    fn url(&self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::Standing => PASSWORD_PRELOGIN_URL.into(),
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::MultiPrelogin => {
                deephatch_prelogin::vaultwarden_loopback_fixture::MULTI_PRELOGIN_URL.into()
            }
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::MultiToken => deephatch_prelogin::fixture_login::MULTI_TOKEN_URL.into(),
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::MultiSync => {
                crate::sync::sync_url_from_token(deephatch_prelogin::fixture_login::MULTI_TOKEN_URL)
            }
            #[cfg(feature = "vaultwarden-loopback-token-fixture")]
            Self::Token => PASSWORD_TOKEN_URL.into(),
            #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
            Self::Sync => crate::sync::sync_fixture_url(),
            #[cfg(all(test, feature = "vaultwarden-loopback-token-fixture"))]
            Self::TokenPort(port) => {
                format!("https://127.0.0.1:{port}/identity/connect/token").into()
            }
            #[cfg(all(test, feature = "vaultwarden-loopback-sync-fixture"))]
            Self::SyncPort(port) => {
                format!("https://127.0.0.1:{port}{}", crate::sync::SYNC_FIXTURE_PATH).into()
            }
            #[cfg(test)]
            Self::TestPort(port) => {
                format!("https://127.0.0.1:{port}/identity/accounts/prelogin/password").into()
            }
        }
    }
}

/// One HTTPS POST to the endpoint with the fixture-only trust anchor. The
/// response body is read into the caller-owned buffer, bounded to `cap`
/// bytes, after enforcing status, media, encoding, and framing limits.
/// Redirects, proxies, and retries are disabled. The buffer is left with
/// whatever was read on failure; secret-handling callers must pre-wrap it.
/// One planned bounded exchange: everything except the caller-owned buffer.
/// The sync probe reuses this seam for its single authorized GET; the bearer
/// value, if any, is supplied as an already-constructed sensitive header.
struct ExchangePlan<'a> {
    endpoint: FixtureEndpoint,
    trust: &'a Certificate<'static>,
    method: PlanMethod,
    body: &'a [u8],
    content_type: &'a str,
    cap: usize,
    timeout: Duration,
}

enum PlanMethod {
    Post,
    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    AuthorizedSync(HeaderValue),
}

fn bounded_exchange(
    request: ExchangePlan<'_>,
    into: &mut Vec<u8>,
) -> Result<StatusCode, HttpTransportError> {
    let ExchangePlan {
        endpoint,
        trust,
        method,
        body,
        content_type,
        cap,
        timeout,
    } = request;
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::new_with_certs(std::slice::from_ref(trust)))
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
    let url = endpoint.url();
    let mut response = match method {
        PlanMethod::Post => agent
            .post(url.as_ref())
            .header(header::ACCEPT, "application/json")
            .header(header::ACCEPT_ENCODING, "identity")
            .header(header::CONNECTION, "close")
            .header(header::CONTENT_TYPE, content_type)
            .send(body),
        #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
        PlanMethod::AuthorizedSync(authorization) => {
            if !endpoint.is_sync() {
                return Err(HttpTransportError::RequestFailed);
            }
            agent
                .get(url.as_ref())
                .header(header::ACCEPT, "application/json")
                .header(header::ACCEPT_ENCODING, "identity")
                .header(header::CONNECTION, "close")
                .header(header::AUTHORIZATION, authorization)
                .call()
        }
    }
    .map_err(|_| HttpTransportError::RequestFailed)?;
    let status = response.status();
    let cap = endpoint
        .response_cap(status, cap)
        .ok_or(HttpTransportError::UnexpectedStatus)? as u64;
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
    let media = single(header::CONTENT_TYPE)
        .ok()
        .flatten()
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"));
    if !media {
        return Err(HttpTransportError::UnexpectedContentType);
    }
    match single(header::CONTENT_ENCODING) {
        Ok(None) => (),
        Ok(Some(h)) if h.to_str().is_ok_and(|s| s.eq_ignore_ascii_case("identity")) => (),
        _ => return Err(HttpTransportError::UnexpectedEncoding),
    }
    let declared = match single(header::CONTENT_LENGTH) {
        Ok(None) => None,
        Ok(Some(h)) => Some(
            h.to_str()
                .ok()
                .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
                .ok_or(HttpTransportError::BodyReadFailed)?,
        ),
        Err(()) => return Err(HttpTransportError::BodyReadFailed),
    };
    match single(header::TRANSFER_ENCODING) {
        Ok(None) => (),
        Ok(Some(h)) if declared.is_none() && h.as_bytes().eq_ignore_ascii_case(b"chunked") => (),
        _ => return Err(HttpTransportError::BodyReadFailed),
    }
    if declared.is_some_and(|len| len > cap) {
        return Err(HttpTransportError::ResponseTooLarge);
    }
    into.clear();
    response
        .body_mut()
        .as_reader()
        .take(cap + 1)
        .read_to_end(into)
        .map_err(|_| HttpTransportError::BodyReadFailed)?;
    if into.len() as u64 > cap {
        return Err(HttpTransportError::ResponseTooLarge);
    }
    if declared.is_some_and(|len| len != into.len() as u64) {
        return Err(HttpTransportError::BodyReadFailed);
    }
    Ok(status)
}

#[cfg(feature = "vaultwarden-loopback-sync-fixture")]
pub mod sync;
#[cfg(test)]
mod tests;
#[cfg(feature = "vaultwarden-loopback-token-fixture")]
pub mod token;
