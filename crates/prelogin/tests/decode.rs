use deephatch_core::kdf_policy::{AdvertisedKdf, KdfRejection};
use deephatch_prelogin::{
    MAX_PRELOGIN_BYTES, MAX_SALT_BYTES, PreloginError, decode_password_prelogin,
};
use serde_json::{Value, json};

fn modern() -> Value {
    json!({"kdfSettings":{"kdfType":0,"iterations":600_000},"salt":"Synthetic-Key-Salt"})
}

fn decode_error(value: &Value) -> PreloginError {
    decode_password_prelogin(&serde_json::to_vec(value).unwrap())
        .err()
        .unwrap()
}

#[test]
fn requires_and_preserves_the_exact_modern_parameters_and_salt() {
    let parsed = decode_password_prelogin(&serde_json::to_vec(&modern()).unwrap()).unwrap();
    assert_eq!(parsed.salt(), "Synthetic-Key-Salt");
    assert_eq!(
        parsed.kdf().parameters(),
        AdvertisedKdf {
            algorithm: 0,
            iterations: 600_000,
            memory_mib: None,
            parallelism: None,
        }
    );
}

#[test]
fn accepts_matching_flat_aliases_and_null_unused_fields() {
    let bytes = br#"{"kdf":0,"kdfIterations":600000,"kdfMemory":null,"kdfParallelism":null,
        "kdfSettings":{"kdfType":0,"iterations":600000,"memory":null,"parallelism":null},"salt":"synthetic"}"#;
    assert_eq!(
        decode_password_prelogin(bytes)
            .unwrap()
            .kdf()
            .parameters()
            .iterations,
        600_000
    );
    let argon = br#"{"kdf":1,"kdfIterations":6,"kdfMemory":32,"kdfParallelism":4,
        "kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4},"salt":"synthetic"}"#;
    assert_eq!(
        decode_password_prelogin(argon).unwrap().kdf().parameters(),
        AdvertisedKdf {
            algorithm: 1,
            iterations: 6,
            memory_mib: Some(32),
            parallelism: Some(4),
        }
    );
}

#[test]
fn rejects_conflicting_partial_or_algorithm_foreign_flat_aliases() {
    for fields in [
        json!({"kdf":0}),
        json!({"kdfIterations":600_000}),
        json!({"kdf":1,"kdfIterations":600_000}),
        json!({"kdf":0,"kdfIterations":600_001}),
        json!({"kdf":0,"kdfIterations":600_000,"kdfMemory":0}),
    ] {
        let mut input = modern();
        input
            .as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        assert_eq!(decode_error(&input), PreloginError::ConflictingAliases);
    }
}

#[test]
fn never_falls_back_to_flat_fields_on_missing_or_invalid_structured_data() {
    for structured in [
        None,
        Some(Value::Null),
        Some(json!({"kdfType":0})),
        Some(json!({"kdfType":0,"iterations":0})),
    ] {
        let mut input = json!({"kdf":0,"kdfIterations":600_000,"salt":"synthetic"});
        if let Some(value) = structured {
            input["kdfSettings"] = value;
        }
        assert!(decode_password_prelogin(&serde_json::to_vec(&input).unwrap()).is_err());
    }
}

#[test]
fn rejects_negative_fractional_string_and_out_of_range_wire_numbers_before_normalizing() {
    for field in ["iterations", "memory", "parallelism"] {
        for value in [json!(-1), json!(4_294_967_296_u64), json!(3.5), json!("32")] {
            let mut wire = json!({"kdfSettings":{"kdfType":1,"iterations":6,"memory":32,"parallelism":4},"salt":"synthetic"});
            wire["kdfSettings"][field] = value;
            assert_eq!(
                decode_error(&wire),
                PreloginError::InvalidResponse,
                "{field}"
            );
        }
    }
}

#[test]
fn requires_named_fields_at_both_prelogin_object_boundaries() {
    for bad in [
        br#"["synthetic",{"kdfType":0,"iterations":600000},null,null,null,null]"#.as_slice(),
        br#"{"salt":"synthetic","kdfSettings":[0,600000,null,null]}"#,
    ] {
        assert_eq!(
            decode_password_prelogin(bad).err(),
            Some(PreloginError::InvalidResponse)
        );
    }
}

#[test]
fn rejects_duplicate_extra_and_trailing_fields() {
    for bad in [
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000,"iterations":600000},"salt":"synthetic"}"#.as_slice(),
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"synthetic","salt":"synthetic"}"#,
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"synthetic","kdf":null,"kdf":null}"#,
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000,"memoryMiB":32},"salt":"synthetic"}"#,
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"synthetic","extra":true}"#,
        br#"{"kdfSettings":{"kdfType":0,"iterations":600000},"salt":"synthetic"}{}"#,
    ] {
        assert_eq!(decode_password_prelogin(bad).err(), Some(PreloginError::InvalidResponse));
    }
}

#[test]
fn rejects_oversized_response_and_missing_blank_or_oversized_salt() {
    assert_eq!(
        decode_password_prelogin(&vec![b' '; MAX_PRELOGIN_BYTES + 1]).err(),
        Some(PreloginError::ResponseTooLarge)
    );
    let mut input = modern();
    input.as_object_mut().unwrap().remove("salt");
    assert_eq!(decode_error(&input), PreloginError::MissingSalt);
    for salt in [
        String::new(),
        " \t\n".to_owned(),
        "x".repeat(MAX_SALT_BYTES + 1),
    ] {
        input["salt"] = json!(salt);
        assert_eq!(decode_error(&input), PreloginError::InvalidSalt);
    }
    input["salt"] = json!("x".repeat(MAX_SALT_BYTES));
    assert_eq!(
        decode_password_prelogin(&serde_json::to_vec(&input).unwrap())
            .unwrap()
            .salt()
            .len(),
        MAX_SALT_BYTES
    );
}

#[test]
fn rejects_the_loopback_vaultwarden_null_salt_shape_without_fallback() {
    let bytes = br#"{"kdf":0,"kdfIterations":600000,"kdfMemory":null,"kdfParallelism":null,
        "kdfSettings":{"kdfType":0,"iterations":600000,"memory":null,"parallelism":null},"salt":null}"#;
    assert_eq!(
        decode_password_prelogin(bytes).err(),
        Some(PreloginError::MissingSalt)
    );
}

#[test]
fn accepts_exactly_the_response_cap_and_rejects_one_byte_more() {
    let mut bytes = serde_json::to_vec(&modern()).unwrap();
    bytes.resize(MAX_PRELOGIN_BYTES, b' ');
    assert!(decode_password_prelogin(&bytes).is_ok());
    bytes.push(b' ');
    assert_eq!(
        decode_password_prelogin(&bytes).err(),
        Some(PreloginError::ResponseTooLarge)
    );
}

#[test]
fn applies_the_existing_policy_and_keeps_server_input_out_of_diagnostics() {
    let input = br#"{"kdfSettings":{"kdfType":0,"iterations":599999},"salt":"DO_NOT_LOG_THIS_SYNTHETIC_SALT"}"#;
    let err = decode_password_prelogin(input).err().unwrap();
    assert_eq!(
        err,
        PreloginError::RejectedKdf(KdfRejection::BelowSecurityFloor)
    );
    assert!(!format!("{err:?}").contains("DO_NOT_LOG"));
    let input = json!({"kdfSettings":{"kdfType":1,"iterations":5,"memory":256,"parallelism":4},"salt":"synthetic"});
    assert_eq!(
        decode_error(&input),
        PreloginError::RejectedKdf(KdfRejection::AboveResourceCeiling)
    );
}
