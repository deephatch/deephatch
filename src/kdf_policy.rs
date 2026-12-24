//! Policy validation for untrusted, already-decoded prelogin KDF parameters.
//! This module does not derive keys, perform I/O, or provide a compatibility fallback.

const PBKDF2_MIN_ITERATIONS: u32 = 600_000;
const PBKDF2_MAX_ITERATIONS: u32 = 2_000_000;
const ARGON2ID_MIN_ITERATIONS: u32 = 3;
const ARGON2ID_MAX_ITERATIONS: u32 = 10;
const ARGON2ID_MIN_MEMORY_MIB: u32 = 32;
const ARGON2ID_MAX_MEMORY_MIB: u32 = 256;
const ARGON2ID_MIN_PARALLELISM: u32 = 1;
const ARGON2ID_MAX_PARALLELISM: u32 = 8;
const ARGON2ID_MAX_MIB_PASSES: u64 = 1024;

/// Normalized parameters from an untrusted server response. Parse and validate
/// the negotiated wire format before constructing this value; do not supply defaults.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdvertisedKdf {
    /// Bitwarden wire identifier: `0` for PBKDF2-SHA256, `1` for Argon2id.
    pub algorithm: i64,
    pub iterations: u32,
    /// Memory in mebibytes, not bytes or kibibytes.
    pub memory_mib: Option<u32>,
    pub parallelism: Option<u32>,
}

/// Parameters that passed policy without modification. The SDK adapter should
/// require this value before it starts password derivation.
///
/// ```compile_fail
/// use deephatch_core::kdf_policy::{AdvertisedKdf, ValidatedKdf};
/// let _ = ValidatedKdf(AdvertisedKdf {
///     algorithm: 0, iterations: 1, memory_mib: None, parallelism: None,
/// });
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedKdf(AdvertisedKdf);

impl ValidatedKdf {
    pub const fn parameters(self) -> AdvertisedKdf {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KdfRejection {
    UnsupportedAlgorithm,
    InvalidShape,
    BelowSecurityFloor,
    AboveResourceCeiling,
}

/// Accept only exact supported parameter sets inside local security and resource bounds.
pub fn validate_prelogin_kdf(raw: AdvertisedKdf) -> Result<ValidatedKdf, KdfRejection> {
    match raw.algorithm {
        0 => {
            if raw.memory_mib.is_some() || raw.parallelism.is_some() {
                return Err(KdfRejection::InvalidShape);
            }
            require_range(raw.iterations, PBKDF2_MIN_ITERATIONS, PBKDF2_MAX_ITERATIONS)?;
        }
        1 => {
            let (Some(memory), Some(parallelism)) = (raw.memory_mib, raw.parallelism) else {
                return Err(KdfRejection::InvalidShape);
            };
            require_range(
                raw.iterations,
                ARGON2ID_MIN_ITERATIONS,
                ARGON2ID_MAX_ITERATIONS,
            )?;
            require_range(memory, ARGON2ID_MIN_MEMORY_MIB, ARGON2ID_MAX_MEMORY_MIB)?;
            require_range(
                parallelism,
                ARGON2ID_MIN_PARALLELISM,
                ARGON2ID_MAX_PARALLELISM,
            )?;
            if u64::from(memory) * u64::from(raw.iterations) > ARGON2ID_MAX_MIB_PASSES {
                return Err(KdfRejection::AboveResourceCeiling);
            }
        }
        _ => return Err(KdfRejection::UnsupportedAlgorithm),
    }
    Ok(ValidatedKdf(raw))
}

fn require_range(value: u32, min: u32, max: u32) -> Result<(), KdfRejection> {
    if value < min {
        Err(KdfRejection::BelowSecurityFloor)
    } else if value > max {
        Err(KdfRejection::AboveResourceCeiling)
    } else {
        Ok(())
    }
}
