//! Strict boundary for the pinned modern password prelogin response.
//!
//! This does not send requests, call the SDK, or perform authentication.

use deephatch_core::kdf_policy::{
    AdvertisedKdf, KdfRejection, ValidatedKdf, validate_prelogin_kdf,
};
use serde::de::{MapAccess, Visitor, value::MapAccessDeserializer};
use serde::{Deserialize, Deserializer};
use std::{fmt, marker::PhantomData};

#[cfg(feature = "vaultwarden-loopback-login-fixture")]
pub mod fixture_login;
#[cfg(feature = "vaultwarden-loopback-fixture")]
pub mod vaultwarden_loopback_fixture;

pub const MAX_PRELOGIN_BYTES: usize = 8192;
pub const MAX_SALT_BYTES: usize = 1024;

/// No input text, salt, identifier, or server response is retained in errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreloginError {
    ResponseTooLarge,
    InvalidResponse,
    MissingSalt,
    InvalidSalt,
    ConflictingAliases,
    RejectedKdf(KdfRejection),
    #[cfg(feature = "vaultwarden-loopback-fixture")]
    FixtureScopeMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaltSource {
    Server,
    #[cfg(feature = "vaultwarden-loopback-fixture")]
    VaultwardenLoopbackAccount,
    #[cfg(feature = "vaultwarden-live-multi-login-fixture")]
    VaultwardenMultiAccount,
}

/// The exact salt and validated parameters, owned by the native caller.
/// Deliberately not `Debug` or serializable: the salt can contain an identifier.
pub struct PasswordPrelogin {
    salt: String,
    salt_source: SaltSource,
    kdf: ValidatedKdf,
}

impl PasswordPrelogin {
    pub fn salt(&self) -> &str {
        &self.salt
    }

    pub const fn salt_source(&self) -> SaltSource {
        self.salt_source
    }

    pub const fn kdf(&self) -> ValidatedKdf {
        self.kdf
    }
}

#[derive(Default)]
enum WireSalt {
    #[default]
    Missing,
    Null,
    Explicit(String),
}

fn deserialize_salt<'de, D: Deserializer<'de>>(d: D) -> Result<WireSalt, D::Error> {
    Ok(match Option::<String>::deserialize(d)? {
        Some(salt) => WireSalt::Explicit(salt),
        None => WireSalt::Null,
    })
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WirePrelogin {
    #[serde(default, deserialize_with = "deserialize_salt")]
    salt: WireSalt,
    kdf_settings: Object<WireKdf>,
    kdf: Option<i64>,
    kdf_iterations: Option<u32>,
    kdf_memory: Option<u32>,
    kdf_parallelism: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WireKdf {
    kdf_type: i64,
    iterations: u32,
    memory: Option<u32>,
    parallelism: Option<u32>,
}

/// Decode exactly one bounded response. Transport must independently cap its
/// read before buffering bytes. The response and its `kdfSettings` must be JSON
/// objects with named fields.
pub fn decode_password_prelogin(bytes: &[u8]) -> Result<PasswordPrelogin, PreloginError> {
    decode_with_salt(bytes, |salt| match salt {
        WireSalt::Explicit(salt) => Ok((salt, SaltSource::Server)),
        WireSalt::Missing | WireSalt::Null => Err(PreloginError::MissingSalt),
    })
}

fn decode_with_salt(
    bytes: &[u8],
    select_salt: impl FnOnce(WireSalt) -> Result<(String, SaltSource), PreloginError>,
) -> Result<PasswordPrelogin, PreloginError> {
    if bytes.len() > MAX_PRELOGIN_BYTES {
        return Err(PreloginError::ResponseTooLarge);
    }
    let Object(wire): Object<WirePrelogin> =
        serde_json::from_slice(bytes).map_err(|_| PreloginError::InvalidResponse)?;
    let (salt, salt_source) = select_salt(wire.salt)?;
    if salt.len() > MAX_SALT_BYTES || salt.trim().is_empty() {
        return Err(PreloginError::InvalidSalt);
    }
    let Object(settings) = wire.kdf_settings;
    let advertised = AdvertisedKdf {
        algorithm: settings.kdf_type,
        iterations: settings.iterations,
        memory_mib: settings.memory,
        parallelism: settings.parallelism,
    };
    let kdf = validate_prelogin_kdf(advertised).map_err(PreloginError::RejectedKdf)?;

    let supplied = (
        wire.kdf,
        wire.kdf_iterations,
        wire.kdf_memory,
        wire.kdf_parallelism,
    );
    let expected = (
        Some(advertised.algorithm),
        Some(advertised.iterations),
        advertised.memory_mib,
        advertised.parallelism,
    );
    // Null legacy fields are equivalent to absent fields. If any alias carries a
    // value, the complete alias tuple must agree with the validated settings.
    if supplied != (None, None, None, None) && supplied != expected {
        return Err(PreloginError::ConflictingAliases);
    }
    Ok(PasswordPrelogin {
        salt,
        salt_source,
        kdf,
    })
}
