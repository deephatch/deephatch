use deephatch_core::kdf_policy::{AdvertisedKdf, KdfRejection, validate_prelogin_kdf};

fn pbkdf2(iterations: u32) -> AdvertisedKdf {
    AdvertisedKdf {
        algorithm: 0,
        iterations,
        memory_mib: None,
        parallelism: None,
    }
}

fn argon2id(iterations: u32, memory_mib: u32, parallelism: u32) -> AdvertisedKdf {
    AdvertisedKdf {
        algorithm: 1,
        iterations,
        memory_mib: Some(memory_mib),
        parallelism: Some(parallelism),
    }
}

#[test]
fn accepts_upstream_defaults_without_changing_any_value() {
    for advertised in [pbkdf2(600_000), argon2id(6, 32, 4)] {
        assert_eq!(
            validate_prelogin_kdf(advertised).unwrap().parameters(),
            advertised
        );
    }
}

#[test]
fn preserves_valid_non_default_configurations() {
    for advertised in [pbkdf2(1_250_000), argon2id(3, 64, 4), argon2id(7, 96, 6)] {
        assert_eq!(
            validate_prelogin_kdf(advertised).unwrap().parameters(),
            advertised
        );
    }
}

#[test]
fn rejects_unknown_algorithms_instead_of_falling_back() {
    for algorithm in [-1, 2, i64::MAX] {
        let mut advertised = pbkdf2(600_000);
        advertised.algorithm = algorithm;
        assert_eq!(
            validate_prelogin_kdf(advertised),
            Err(KdfRejection::UnsupportedAlgorithm)
        );
    }
}

#[test]
fn pbkdf2_does_not_accept_argon_parameters() {
    for (memory_mib, parallelism) in [(Some(0), None), (None, Some(0)), (Some(32), Some(4))] {
        let advertised = AdvertisedKdf {
            memory_mib,
            parallelism,
            ..pbkdf2(600_000)
        };
        assert_eq!(
            validate_prelogin_kdf(advertised),
            Err(KdfRejection::InvalidShape)
        );
    }
}

#[test]
fn argon2id_requires_explicit_memory_and_parallelism() {
    for (memory_mib, parallelism) in [(None, Some(4)), (Some(32), None), (None, None)] {
        let advertised = AdvertisedKdf {
            memory_mib,
            parallelism,
            ..argon2id(6, 32, 4)
        };
        assert_eq!(
            validate_prelogin_kdf(advertised),
            Err(KdfRejection::InvalidShape)
        );
    }
}

#[test]
fn enforces_pbkdf2_floors_and_ceilings_inclusively() {
    for iterations in [600_000, 2_000_000] {
        assert!(validate_prelogin_kdf(pbkdf2(iterations)).is_ok());
    }
    for iterations in [0, 599_999] {
        assert_eq!(
            validate_prelogin_kdf(pbkdf2(iterations)),
            Err(KdfRejection::BelowSecurityFloor)
        );
    }
    for iterations in [2_000_001, u32::MAX] {
        assert_eq!(
            validate_prelogin_kdf(pbkdf2(iterations)),
            Err(KdfRejection::AboveResourceCeiling)
        );
    }
}

#[test]
fn enforces_argon2id_per_field_boundaries_without_clamping() {
    for input in [argon2id(3, 32, 1), argon2id(10, 32, 8), argon2id(3, 256, 8)] {
        assert_eq!(validate_prelogin_kdf(input).unwrap().parameters(), input);
    }
    for low in [
        argon2id(0, 32, 1),
        argon2id(2, 32, 1),
        argon2id(3, 31, 1),
        argon2id(3, 0, 1),
        argon2id(3, 32, 0),
    ] {
        assert_eq!(
            validate_prelogin_kdf(low),
            Err(KdfRejection::BelowSecurityFloor)
        );
    }
    for high in [
        argon2id(11, 32, 1),
        argon2id(3, 257, 1),
        argon2id(3, 32, 9),
        argon2id(u32::MAX, u32::MAX, u32::MAX),
    ] {
        assert_eq!(
            validate_prelogin_kdf(high),
            Err(KdfRejection::AboveResourceCeiling)
        );
    }
}

#[test]
fn rejects_excess_total_argon2id_work_even_when_each_field_is_valid() {
    for input in [argon2id(4, 256, 4), argon2id(8, 128, 4)] {
        assert!(validate_prelogin_kdf(input).is_ok());
    }
    for input in [
        argon2id(5, 256, 4),
        argon2id(8, 129, 4),
        argon2id(7, 147, 1),
    ] {
        assert_eq!(
            validate_prelogin_kdf(input),
            Err(KdfRejection::AboveResourceCeiling)
        );
    }
}
