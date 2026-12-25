//! Fixed, public RFC 6238 sample only. No input from an account or renderer.
#![cfg(feature = "synthetic-totp")]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Public SHA-1 test key from RFC 6238 Appendix B, encoded as Base32 for the SDK.
const TEST_KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
const PERIOD: u64 = 30;
// Keep the SDK time conversion within the four-digit UTC calendar range.
const END_EXCLUSIVE: u64 = 253_402_300_800;

/// Short-lived synthetic display value. Intentionally neither Debug nor Serialize.
pub struct SampleCode {
    pub code: String,
    /// Exclusive UTC expiry in Unix milliseconds.
    pub expires_at_ms: u64,
}

/// Generate only the built-in example. Authorization and hiding are host duties.
pub fn current_code() -> Option<SampleCode> {
    generate(SystemTime::now(), SystemTime::now)
}

fn generate(now: SystemTime, recheck: impl FnOnce() -> SystemTime) -> Option<SampleCode> {
    let sample = at(now)?;
    // Do not hand out a stale result if generation straddled a rollover.
    let checked = recheck();
    (checked >= now
        && checked.duration_since(UNIX_EPOCH).ok()?.as_millis() < u128::from(sample.expires_at_ms))
    .then_some(sample)
}

fn at(now: SystemTime) -> Option<SampleCode> {
    let elapsed = now.duration_since(UNIX_EPOCH).ok()?;
    let seconds = elapsed.as_secs();
    if seconds >= END_EXCLUSIVE {
        return None;
    }
    let response = bitwarden_vault::generate_totp(TEST_KEY.to_owned(), Some(now.into())).ok()?;
    if u64::from(response.period) != PERIOD
        || response.code.len() != 6
        || !response.code.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let expiry = Duration::from_secs(seconds - seconds % PERIOD + PERIOD);
    Some(SampleCode {
        code: response.code,
        expires_at_ms: u64::try_from(expiry.as_millis()).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc_6238_appendix_b_sha1_vectors() {
        // Compare both the published eight digits and the six-digit display.
        for (seconds, expected) in [
            (59, "94287082"),
            (1_111_111_109, "07081804"),
            (1_111_111_111, "14050471"),
            (1_234_567_890, "89005924"),
            (2_000_000_000, "69279037"),
            (20_000_000_000, "65353130"),
        ] {
            let now = UNIX_EPOCH + Duration::from_secs(seconds);
            let reference = bitwarden_vault::generate_totp(
                format!("otpauth://totp/Example?secret={TEST_KEY}&digits=8"),
                Some(now.into()),
            )
            .unwrap_or_else(|_| panic!("SDK rejected fixed parameters"));
            assert!(reference.code == expected);
            let display = at(now).expect("expected display value");
            assert!(display.code == expected[2..]);
        }
    }

    #[test]
    fn precise_rolling_expiry_and_leading_zeroes() {
        let boundary = UNIX_EPOCH + Duration::from_secs(1_111_111_110);
        let before = at(boundary - Duration::from_millis(1)).unwrap();
        let after = at(boundary).unwrap();
        assert!(before.code == "081804");
        assert!(after.code == "050471");
        assert_eq!(before.expires_at_ms, 1_111_111_110_000);
        assert_eq!(after.expires_at_ms, 1_111_111_140_000);
        assert!(at(boundary + Duration::from_millis(29_999)).unwrap().code == after.code);
    }

    #[test]
    fn discard_on_clock_rollback_or_expiration_during_generation() {
        let now = UNIX_EPOCH + Duration::from_secs(59);
        assert!(generate(now, || now).is_some());
        assert!(generate(now, || now - Duration::from_millis(1)).is_none());
        assert!(generate(now, || now + Duration::from_secs(1)).is_none());
    }

    #[test]
    fn time_bounds_are_checked_before_sdk_conversion() {
        assert!(at(UNIX_EPOCH - Duration::from_secs(1)).is_none());
        assert_eq!(at(UNIX_EPOCH).unwrap().expires_at_ms, 30_000);
        let limit = UNIX_EPOCH + Duration::from_secs(END_EXCLUSIVE);
        assert_eq!(
            at(limit - Duration::from_secs(1)).unwrap().expires_at_ms,
            END_EXCLUSIVE * 1000
        );
        assert!(at(limit).is_none());
    }
}
