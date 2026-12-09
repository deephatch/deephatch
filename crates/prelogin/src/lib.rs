//! Strict boundary for the pinned modern password prelogin response.
//!
//! This does not send requests, call the SDK, or perform authentication.

use deephatch_core::kdf_policy::{
    AdvertisedKdf, KdfRejection, ValidatedKdf, validate_prelogin_kdf,
};
use serde::Deserialize;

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
}

/// The exact salt and validated parameters, owned by the native caller.
/// Deliberately not `Debug` or serializable: the salt can contain an identifier.
pub struct PasswordPrelogin {
    salt: String,
    kdf: ValidatedKdf,
}

impl PasswordPrelogin {
    pub fn salt(&self) -> &str {
        &self.salt
    }

    pub const fn kdf(&self) -> ValidatedKdf {
        self.kdf
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WirePrelogin {
    salt: Option<String>,
    kdf_settings: WireKdf,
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
/// read before buffering bytes; only the modern structured response is authoritative.
pub fn decode_password_prelogin(bytes: &[u8]) -> Result<PasswordPrelogin, PreloginError> {
    if bytes.len() > MAX_PRELOGIN_BYTES {
        return Err(PreloginError::ResponseTooLarge);
    }
    let wire: WirePrelogin =
        serde_json::from_slice(bytes).map_err(|_| PreloginError::InvalidResponse)?;
    let salt = wire.salt.ok_or(PreloginError::MissingSalt)?;
    if salt.len() > MAX_SALT_BYTES || salt.trim().is_empty() {
        return Err(PreloginError::InvalidSalt);
    }
    let advertised = AdvertisedKdf {
        algorithm: wire.kdf_settings.kdf_type,
        iterations: wire.kdf_settings.iterations,
        memory_mib: wire.kdf_settings.memory,
        parallelism: wire.kdf_settings.parallelism,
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
    Ok(PasswordPrelogin { salt, kdf })
}
