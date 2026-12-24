//! Explicit, opt-in support for the synthetic local Vaultwarden fixture only.

use super::{PasswordPrelogin, PreloginError, SaltSource, WireSalt, decode_with_salt};

pub const PASSWORD_PRELOGIN_URL: &str =
    "https://127.0.0.1:18280/identity/accounts/prelogin/password";
pub const ROUNDTRIP_ACCOUNT: &str = "roundtrip@deephatch.test";

/// The caller must supply the verified final HTTPS request URL and the account
/// bound to that request. This function does not make requests or verify TLS.
/// Never substitute a URL read from the response body or an untrusted redirect.
pub fn decode_fixture_prelogin(
    verified_request_url: &str,
    account_email: &str,
    bytes: &[u8],
) -> Result<PasswordPrelogin, PreloginError> {
    if verified_request_url != PASSWORD_PRELOGIN_URL
        || !account_email.trim().eq_ignore_ascii_case(ROUNDTRIP_ACCOUNT)
    {
        return Err(PreloginError::FixtureScopeMismatch);
    }
    decode_for_fixture(bytes, SaltSource::VaultwardenLoopbackAccount)
}

#[cfg(feature = "vaultwarden-live-multi-login-fixture")]
pub const MULTI_PRELOGIN_URL: &str = "https://127.0.0.1:18281/identity/accounts/prelogin/password";

/// Separate exact origin and salt provenance for the disposable multi-item
/// account. As for the one-note path, verification is the transport's job.
#[cfg(feature = "vaultwarden-live-multi-login-fixture")]
pub fn decode_multi_prelogin(
    verified_request_url: &str,
    account_email: &str,
    bytes: &[u8],
) -> Result<PasswordPrelogin, PreloginError> {
    if verified_request_url != MULTI_PRELOGIN_URL || account_email != ROUNDTRIP_ACCOUNT {
        return Err(PreloginError::FixtureScopeMismatch);
    }
    decode_for_fixture(bytes, SaltSource::VaultwardenMultiAccount)
}

fn decode_for_fixture(bytes: &[u8], source: SaltSource) -> Result<PasswordPrelogin, PreloginError> {
    decode_with_salt(bytes, |salt| match salt {
        WireSalt::Null => Ok((ROUNDTRIP_ACCOUNT.to_owned(), source)),
        WireSalt::Explicit(salt) => Ok((salt, SaltSource::Server)),
        WireSalt::Missing => Err(PreloginError::MissingSalt),
    })
}
