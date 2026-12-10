//! Offline validator for one pinned, synthetic Vaultwarden password-login shape.
use base64::{Engine, engine::general_purpose::STANDARD};
use deephatch_core::kdf_policy::{AdvertisedKdf, ValidatedKdf, validate_prelogin_kdf};
use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};
use std::{fmt, marker::PhantomData};

use crate::{PasswordPrelogin, SaltSource, vaultwarden_loopback_fixture::ROUNDTRIP_ACCOUNT};

pub const PASSWORD_TOKEN_URL: &str = "https://127.0.0.1:18280/identity/connect/token";
pub const MAX_LOGIN_RESPONSE_BYTES: usize = 16 * 1024;
const MAX_WRAPPED_KEY_BYTES: usize = 4096;

/// Fixed categories only: neither input strings nor parser diagnostics escape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginResponseError {
    FixtureScopeMismatch,
    ResponseTooLarge,
    InvalidResponse,
    UnsupportedState,
    RejectedKdf,
    PreloginMismatch,
    ConflictingAliases,
    InvalidWrappedKey,
}

/// Wire-validated fixture material, not authenticated or decrypted key data.
/// The result has no token fields and is neither debug-printable nor serializable.
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<deephatch_prelogin::fixture_login::FixtureUnlock>();
/// ```
///
/// ```compile_fail
/// fn require_serializable<T: serde::Serialize>() {}
/// require_serializable::<deephatch_prelogin::fixture_login::FixtureUnlock>();
/// ```
pub struct FixtureUnlock {
    kdf: ValidatedKdf,
    salt: String,
    wrapped_user_key: String,
}

impl FixtureUnlock {
    pub const fn kdf(&self) -> ValidatedKdf {
        self.kdf
    }

    pub fn salt(&self) -> &str {
        &self.salt
    }

    pub fn wrapped_user_key(&self) -> &str {
        &self.wrapped_user_key
    }
}

/// Check bounded, synthetic response bytes. No credential or network handling.
/// The caller supplies the verified endpoint and canonical request account, not
/// values taken from the response. Future transport must bind the response to
/// the same attempt and validate TLS, status, media type and streaming limits.
/// Passing this check does not authenticate a token or verify a wrapped key's MAC.
pub fn decode_fixture_login(
    request_url: &str,
    account: &str,
    prelogin: &PasswordPrelogin,
    bytes: &[u8],
) -> Result<FixtureUnlock, LoginResponseError> {
    use LoginResponseError as Error;
    if request_url != PASSWORD_TOKEN_URL
        || account != ROUNDTRIP_ACCOUNT
        || prelogin.salt_source() != SaltSource::VaultwardenLoopbackAccount
    {
        return Err(Error::FixtureScopeMismatch);
    }
    if bytes.len() > MAX_LOGIN_RESPONSE_BYTES {
        return Err(Error::ResponseTooLarge);
    }
    let Object(wire): Object<Login> =
        serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
    let options = wire.options.0;
    if wire.policy.0.object != "masterPasswordPolicy"
        || options.object != "userDecryptionOptions"
        || wire.account_keys.as_ref().is_some_and(|keys| {
            keys.0.object != "privateKeys" || keys.0.pair.0.object != "publicKeyEncryptionKeyPair"
        })
    {
        return Err(Error::InvalidResponse);
    }
    if wire.force_reset
        || !options.has_password
        || wire.token_type != "Bearer"
        || wire.scope != "api offline_access"
        || wire.expires_in == 0
        || !opaque_token_shape(&wire.access_token)
        || !opaque_token_shape(&wire.refresh_token)
    {
        return Err(Error::UnsupportedState);
    }
    let unlock = options.unlock.ok_or(Error::UnsupportedState)?.0;
    let raw = AdvertisedKdf {
        algorithm: unlock.kdf.0.algorithm,
        iterations: unlock.kdf.0.iterations,
        memory_mib: unlock.kdf.0.memory,
        parallelism: unlock.kdf.0.parallelism,
    };
    let kdf = validate_prelogin_kdf(raw).map_err(|_| Error::RejectedKdf)?;
    if kdf != prelogin.kdf() || unlock.salt != prelogin.salt() {
        return Err(Error::PreloginMismatch);
    }
    let aliases = (
        wire.algorithm,
        wire.iterations,
        wire.memory,
        wire.parallelism,
    );
    if (aliases != (None, None, None, None)
        && aliases
            != (
                Some(raw.algorithm),
                Some(raw.iterations),
                raw.memory_mib,
                raw.parallelism,
            ))
        || wire.key.is_some_and(|s| s != unlock.wrapped_user_key)
        || unlock
            .legacy_key
            .is_some_and(|s| s != unlock.wrapped_user_key)
    {
        return Err(Error::ConflictingAliases);
    }
    if !type_two_framing(&unlock.wrapped_user_key) {
        return Err(Error::InvalidWrappedKey);
    }
    Ok(FixtureUnlock {
        kdf,
        salt: unlock.salt,
        wrapped_user_key: unlock.wrapped_user_key,
    })
}

fn opaque_token_shape(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_graphic())
}

// Only validate the envelope framing. No encryption, key parsing, or MAC check.
fn type_two_framing(value: &str) -> bool {
    if value.len() > MAX_WRAPPED_KEY_BYTES {
        return false;
    }
    let Some(body) = value.strip_prefix("2.") else {
        return false;
    };
    let mut fields = body.split('|');
    let (Some(iv), Some(data), Some(tag), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    let (Ok(iv), Ok(data), Ok(tag)) = (
        STANDARD.decode(iv),
        STANDARD.decode(data),
        STANDARD.decode(tag),
    ) else {
        return false;
    };
    iv.len() == 16 && !data.is_empty() && data.len() % 16 == 0 && tag.len() == 32
}

// Serde's derived struct visitor can also accept positional sequences. Force
// map syntax at each object boundary before it sees the typed fields.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct MapOnly<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for MapOnly<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(MapOnly(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    access_token: String,
    refresh_token: String,
    expires_in: u32,
    token_type: String,
    scope: String,
    #[serde(rename = "ForcePasswordReset")]
    force_reset: bool,
    #[serde(rename = "MasterPasswordPolicy")]
    policy: Object<PasswordPolicy>,
    #[serde(rename = "UserDecryptionOptions")]
    options: Object<DecryptionOptions>,
    #[serde(rename = "PrivateKey")]
    _private_key: Option<String>,
    #[serde(rename = "AccountKeys")]
    account_keys: Option<Object<AccountKeys>>,
    #[serde(rename = "Key")]
    key: Option<String>,
    #[serde(rename = "Kdf")]
    algorithm: Option<i64>,
    #[serde(rename = "KdfIterations")]
    iterations: Option<u32>,
    #[serde(rename = "KdfMemory")]
    memory: Option<u32>,
    #[serde(rename = "KdfParallelism")]
    parallelism: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordPolicy {
    // Only the fixture's no-policy marker is accepted; any policy fields fail.
    #[serde(rename = "Object")]
    object: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecryptionOptions {
    #[serde(rename = "Object")]
    object: String,
    #[serde(rename = "HasMasterPassword")]
    has_password: bool,
    #[serde(rename = "MasterPasswordUnlock")]
    unlock: Option<Object<Unlock>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Unlock {
    kdf: Object<UnlockKdf>,
    salt: String,
    #[serde(rename = "MasterKeyWrappedUserKey")]
    wrapped_user_key: String,
    #[serde(rename = "MasterKeyEncryptedUserKey")]
    legacy_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct UnlockKdf {
    #[serde(rename = "KdfType")]
    algorithm: i64,
    iterations: u32,
    memory: Option<u32>,
    parallelism: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountKeys {
    #[serde(rename = "Object")]
    object: String,
    #[serde(rename = "publicKeyEncryptionKeyPair")]
    pair: Object<AccountKeyPair>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountKeyPair {
    #[serde(rename = "Object")]
    object: String,
    #[serde(rename = "wrappedPrivateKey")]
    _wrapped: String,
    #[serde(rename = "publicKey")]
    _public: Option<String>,
}
