//! Off-by-default password-token transport for the designated synthetic loopback fixture.
//! A successful result means only that bounded HTTPS yielded the pinned unlock
//! shape. No tokens are returned; no SDK, vault access or decryption is involved.

use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD};
use deephatch_prelogin::{
    PasswordPrelogin, SaltSource,
    fixture_login::{
        FixtureUnlock, LoginResponseError, MAX_LOGIN_RESPONSE_BYTES, PASSWORD_TOKEN_URL,
        decode_fixture_login,
    },
};
use ureq::{http::StatusCode, tls::Certificate};
use zeroize::Zeroizing;

use super::{
    ExchangePlan, FixtureEndpoint, HttpTransportError, REQUEST_TIMEOUT, ROUNDTRIP_ACCOUNT,
    TransportError, bounded_exchange, fetch_prelogin, parse_single_ca,
};

#[path = "token_rejection.rs"]
mod rejection;
pub(super) use rejection::MAX_REJECTION_RESPONSE_BYTES;

/// Validated `(algorithm, iterations, memory MiB, parallelism)` for the fixture.
pub type KdfParameters = (i64, u32, Option<u32>, Option<u32>);

const ATTEMPT_LIFETIME: Duration = Duration::from_secs(30);

/// Categorized failures. No derived material, response body or lower-level
/// diagnostics are retained in errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenTransportError {
    Prelogin(TransportError),
    WrongProvenance,
    ExpiredAttempt,
    DerivationFailed,
    FormEncodingFailed,
    RequestFailed,
    UnexpectedStatus,
    /// The pinned fixture returned its exact username-or-password rejection.
    InvalidFixtureCredentials,
    UnexpectedContentType,
    UnexpectedEncoding,
    ResponseTooLarge,
    BodyReadFailed,
    Rejected(LoginResponseError),
}

#[derive(Clone, Copy)]
pub(crate) enum FixtureOrigin {
    Standing,
    #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
    Multi,
    #[cfg(test)]
    TestPort(u16),
}

impl FixtureOrigin {
    fn prelogin(self) -> FixtureEndpoint {
        match self {
            Self::Standing => FixtureEndpoint::Standing,
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::Multi => FixtureEndpoint::MultiPrelogin,
            #[cfg(test)]
            Self::TestPort(port) => FixtureEndpoint::TestPort(port),
        }
    }

    fn token(self) -> FixtureEndpoint {
        match self {
            Self::Standing => FixtureEndpoint::Token,
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::Multi => FixtureEndpoint::MultiToken,
            #[cfg(test)]
            Self::TestPort(port) => FixtureEndpoint::TokenPort(port),
        }
    }

    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    pub(crate) fn sync(self) -> FixtureEndpoint {
        match self {
            Self::Standing => FixtureEndpoint::Sync,
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            Self::Multi => FixtureEndpoint::MultiSync,
            #[cfg(test)]
            Self::TestPort(port) => FixtureEndpoint::SyncPort(port),
        }
    }
}

/// One verified attempt, with no public constructor from prelogin bytes or
/// metadata. Its origin and fixture CA cannot be replaced between requests.
///
/// ```compile_fail
/// fn require_clone<T: Clone>() {}
/// require_clone::<deephatch_fixture_prelogin::token::FixturePasswordAttempt>();
/// ```
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<deephatch_fixture_prelogin::token::FixturePasswordAttempt>();
/// ```
///
/// ```compile_fail
/// use deephatch_fixture_prelogin::token::FixturePasswordAttempt;
/// fn reuse(attempt: FixturePasswordAttempt) {
///     let _ = attempt.exchange(|_, _| Err(()));
///     let _ = attempt.exchange(|_, _| Err(()));
/// }
/// ```
pub struct FixturePasswordAttempt {
    prelogin: PasswordPrelogin,
    origin: FixtureOrigin,
    trust: Certificate<'static>,
    expires_at: Instant,
}

impl FixturePasswordAttempt {
    /// Obtain bounded HTTPS prelogin at the fixed fixture origin using only
    /// the supplied public fixture CA. This blocking operation accepts no
    /// credential. Use only for the designated synthetic account.
    pub fn begin(fixture_ca_pem: &[u8]) -> Result<Self, TokenTransportError> {
        Self::begin_at(FixtureOrigin::Standing, fixture_ca_pem)
    }

    pub(crate) fn begin_at(
        origin: FixtureOrigin,
        fixture_ca_pem: &[u8],
    ) -> Result<Self, TokenTransportError> {
        let trust = parse_single_ca(fixture_ca_pem).map_err(TokenTransportError::Prelogin)?;
        let prelogin = fetch_prelogin(origin.prelogin(), &trust, REQUEST_TIMEOUT)
            .map_err(TokenTransportError::Prelogin)?;
        let expected = match origin {
            #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
            FixtureOrigin::Multi => SaltSource::VaultwardenMultiAccount,
            _ => SaltSource::VaultwardenLoopbackAccount,
        };
        if prelogin.salt_source() != expected {
            return Err(TokenTransportError::WrongProvenance);
        }
        let expires_at = Instant::now()
            .checked_add(ATTEMPT_LIFETIME)
            .ok_or(TokenTransportError::ExpiredAttempt)?;
        Ok(Self {
            prelogin,
            origin,
            trust,
            expires_at,
        })
    }

    /// Derive through the caller's trusted native adapter using this attempt's
    /// validated KDF and exact salt, then issue one bounded token POST. The
    /// callback returns only the derived 32-byte authentication value; no raw
    /// password, arbitrary request data, or endpoint crosses this API. Failure
    /// consumes the attempt too. Its 30-second lifetime starts after verified
    /// prelogin, and the output contains no tokens.
    pub fn exchange(
        self,
        derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
    ) -> Result<FixtureUnlock, TokenTransportError> {
        self.exchange_with_clock(Instant::now, derive)
    }

    fn exchange_with_clock(
        self,
        mut now: impl FnMut() -> Instant,
        derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
    ) -> Result<FixtureUnlock, TokenTransportError> {
        let Self {
            prelogin,
            origin,
            trust,
            expires_at,
        } = self;
        exchange_parts(
            &prelogin,
            origin,
            &trust,
            expires_at,
            &mut now,
            derive,
            |_| (),
        )
        .map(|(unlock, ())| unlock)
    }

    /// Crate-internal view for the sync probe; nothing else may reach the
    /// attempt's internals.
    #[cfg(feature = "vaultwarden-loopback-sync-fixture")]
    pub(crate) fn sync_parts(
        &self,
    ) -> (
        &PasswordPrelogin,
        FixtureOrigin,
        &Certificate<'static>,
        Instant,
    ) {
        (&self.prelogin, self.origin, &self.trust, self.expires_at)
    }
}

/// One token POST over verified prelogin, origin and trust. Only the private
/// sync path reads a bearer from the validated, bounded response.
pub(crate) fn exchange_parts<T>(
    prelogin: &PasswordPrelogin,
    origin: FixtureOrigin,
    trust: &Certificate<'static>,
    expires_at: Instant,
    mut now: impl FnMut() -> Instant,
    derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
    select: impl FnOnce(&[u8]) -> T,
) -> Result<(FixtureUnlock, T), TokenTransportError> {
    if now() >= expires_at {
        return Err(TokenTransportError::ExpiredAttempt);
    }
    let p = prelogin.kdf().parameters();
    let form = {
        let derived = derive(
            (p.algorithm, p.iterations, p.memory_mib, p.parallelism),
            prelogin.salt(),
        )
        .map_err(|()| TokenTransportError::DerivationFailed)?;
        build_token_form(&derived)?
    };
    let mut bytes = Zeroizing::new(Vec::with_capacity(MAX_LOGIN_RESPONSE_BYTES + 1));
    let now = now();
    if now >= expires_at {
        return Err(TokenTransportError::ExpiredAttempt);
    }
    let timeout = REQUEST_TIMEOUT.min(expires_at.duration_since(now));
    let status = bounded_exchange(
        ExchangePlan {
            endpoint: origin.token(),
            trust,
            method: super::PlanMethod::Post,
            body: form.as_bytes(),
            content_type: "application/x-www-form-urlencoded",
            cap: MAX_LOGIN_RESPONSE_BYTES,
            timeout,
        },
        &mut bytes,
    )?;
    drop(form);
    if status == StatusCode::BAD_REQUEST {
        return Err(if rejection::is_invalid_credentials(&bytes) {
            TokenTransportError::InvalidFixtureCredentials
        } else {
            TokenTransportError::UnexpectedStatus
        });
    }
    let unlock = match origin {
        #[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
        FixtureOrigin::Multi => {
            use deephatch_prelogin::fixture_login::{MULTI_TOKEN_URL, decode_multi_login};
            decode_multi_login(MULTI_TOKEN_URL, ROUNDTRIP_ACCOUNT, prelogin, &bytes)
        }
        _ => decode_fixture_login(PASSWORD_TOKEN_URL, ROUNDTRIP_ACCOUNT, prelogin, &bytes),
    }
    .map_err(TokenTransportError::Rejected)?;
    Ok((unlock, select(&bytes)))
}

impl From<HttpTransportError> for TokenTransportError {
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

fn append_field(form: &mut String, name: &str, value: &str) {
    if !form.is_empty() {
        form.push('&');
    }
    form.push_str(name);
    form.push('=');
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                form.push(char::from(byte))
            }
            _ => {
                form.push('%');
                form.push(char::from(HEX[usize::from(byte >> 4)]));
                form.push(char::from(HEX[usize::from(byte & 0x0f)]));
            }
        }
    }
}

fn build_token_form(derived: &[u8; 32]) -> Result<Zeroizing<String>, TokenTransportError> {
    let mut encoded = Zeroizing::new([0u8; 44]);
    let length = STANDARD
        .encode_slice(derived, &mut encoded[..])
        .map_err(|_| TokenTransportError::FormEncodingFailed)?;
    let password = std::str::from_utf8(&encoded[..length])
        .map_err(|_| TokenTransportError::FormEncodingFailed)?;
    let fields = [
        ("grant_type", "password"),
        ("username", ROUNDTRIP_ACCOUNT),
        ("password", password),
        ("scope", "api offline_access"),
        ("client_id", "desktop"),
        ("deviceIdentifier", "00000000-0000-0000-0000-000000000000"),
        ("deviceName", "deephatch-fixture"),
        ("deviceType", "7"),
    ];
    // Reserve for the fully escaped form in one allocation. Never format or
    // log derived material. The Base64 intermediate is wiped on return.
    let cap = fields
        .iter()
        .map(|(name, value)| name.len() + 2 + value.len() * 3)
        .sum();
    let mut form = Zeroizing::new(String::with_capacity(cap));
    for (name, value) in fields {
        append_field(&mut form, name, value);
    }
    Ok(form)
}

#[cfg(test)]
#[path = "token_tests.rs"]
mod tests;
