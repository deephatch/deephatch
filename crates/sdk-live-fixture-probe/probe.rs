//! Test-only proof for the dedicated loopback fixture. Never logs secrets.

use std::{
    env,
    fs::{self, File},
    io::{Cursor, Read},
    path::PathBuf,
};

use bitwarden_core::key_management::{MasterPasswordAuthenticationData, MasterPasswordUnlockData};
use bitwarden_crypto::{EncString, KeyStore, PrimitiveEncryptable};
use deephatch_core::SessionGate;
use deephatch_fixture_prelogin::{
    MAX_FIXTURE_CA_BYTES,
    sync::{FixtureSyncRead, SyncTransportError},
    token::{FixturePasswordAttempt, KdfParameters, TokenTransportError},
};
use zeroize::Zeroizing;

#[path = "../synthetic-client/src/sdk.rs"]
mod sdk;
use sdk::{FixtureKeyIds, SdkError, sdk_item_key, sdk_kdf, sdk_unlock};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProbeError {
    Kdf,
    Derivation,
    Envelope,
    Unlock,
    Decryption,
    Session,
    LocalInput,
    Prelogin(TokenTransportError),
    Sync(SyncTransportError),
    WrongPasswordExchange(TokenTransportError),
    WrongPasswordUnexpectedlyAccepted,
}

impl From<SdkError> for ProbeError {
    fn from(error: SdkError) -> Self {
        match error {
            SdkError::Kdf => Self::Kdf,
            SdkError::Envelope => Self::Envelope,
            SdkError::Unlock => Self::Unlock,
            SdkError::Decryption => Self::Decryption,
        }
    }
}

fn derive_fixture_auth(
    params: KdfParameters,
    salt: &str,
    password: &str,
) -> Result<Zeroizing<[u8; 32]>, ProbeError> {
    let data = MasterPasswordAuthenticationData::derive(password, &sdk_kdf(params)?, salt)
        .map_err(|_| ProbeError::Derivation)?;
    let bytes = Zeroizing::new(data.master_password_authentication_hash.into_bytes());
    let mut out = Zeroizing::new([0u8; 32]);
    if bytes.len() != out.len() {
        return Err(ProbeError::Derivation);
    }
    out.copy_from_slice(&bytes);
    Ok(out)
}

fn open_sdk_note(
    unlock: &MasterPasswordUnlockData,
    password: &str,
    encrypted: &str,
    item_key: Option<&str>,
) -> Result<Zeroizing<String>, ProbeError> {
    let encrypted = EncString::parse_strict(encrypted).map_err(|_| ProbeError::Envelope)?;
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = unlock
        .unwrap_to_context(password, &mut context)
        .map_err(|_| ProbeError::Unlock)?;
    let note_key = sdk_item_key(&mut context, user_key, item_key)?;
    Ok(Zeroizing::new(sdk::decrypt_field(
        &mut context,
        note_key,
        &encrypted,
    )?))
}

fn verify_local_lock(
    note: Zeroizing<String>,
    check: impl FnOnce(&str) -> bool,
) -> Result<(), ProbeError> {
    let mut gate = SessionGate::new();
    let attempt = gate.begin_unlock().ok_or(ProbeError::Session)?;
    if gate.permit().is_some() || !gate.finish_unlock(attempt, Some(note)) {
        return Err(ProbeError::Session);
    }
    check_and_lock(&mut gate, check)
}

fn check_and_lock(
    gate: &mut SessionGate<Zeroizing<String>>,
    check: impl FnOnce(&str) -> bool,
) -> Result<(), ProbeError> {
    let permit = gate.permit().ok_or(ProbeError::Session)?;
    let before = gate.with_session(&permit, |note| check(note));
    gate.lock();
    if before != Some(true)
        || gate.permit().is_some()
        || gate.with_session(&permit, |_| ()).is_some()
    {
        return Err(ProbeError::Session);
    }
    Ok(())
}

const MAX_PASSWORD_BYTES: usize = 1024;

fn load_fixture_password(reader: impl Read) -> Result<Zeroizing<Vec<u8>>, ProbeError> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(MAX_PASSWORD_BYTES + 1));
    reader
        .take((MAX_PASSWORD_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ProbeError::LocalInput)?;
    if bytes.len() > MAX_PASSWORD_BYTES {
        return Err(ProbeError::LocalInput);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    if bytes.is_empty()
        || bytes.iter().any(|byte| matches!(byte, 0 | b'\r' | b'\n'))
        || std::str::from_utf8(&bytes).is_err()
    {
        return Err(ProbeError::LocalInput);
    }
    Ok(bytes)
}

#[cfg(unix)]
fn local_fixture_inputs() -> Result<(Vec<u8>, Zeroizing<Vec<u8>>), ProbeError> {
    use std::os::unix::fs::PermissionsExt;
    if env::var_os("DEEPHATCH_RUN_LIVE_SYNTHETIC_FIXTURE").as_deref()
        != Some(std::ffi::OsStr::new("1"))
    {
        return Err(ProbeError::LocalInput);
    }
    let root = PathBuf::from(env::var_os("HOME").ok_or(ProbeError::LocalInput)?)
        .join(".local/state/deephatch/vaultwarden");
    let password_path = root.join("roundtrip-password");
    let ca_path = root.join("tls/ca.crt");
    for path in [&password_path, &ca_path] {
        let m = fs::symlink_metadata(path).map_err(|_| ProbeError::LocalInput)?;
        if !m.file_type().is_file() || m.permissions().mode() & 0o077 != 0 {
            return Err(ProbeError::LocalInput);
        }
    }
    let password =
        load_fixture_password(File::open(password_path).map_err(|_| ProbeError::LocalInput)?)?;
    let mut ca = Vec::with_capacity(MAX_FIXTURE_CA_BYTES + 1);
    File::open(ca_path)
        .and_then(|f| {
            f.take((MAX_FIXTURE_CA_BYTES + 1) as u64)
                .read_to_end(&mut ca)
        })
        .map_err(|_| ProbeError::LocalInput)?;
    if ca.is_empty() || ca.len() > MAX_FIXTURE_CA_BYTES {
        return Err(ProbeError::LocalInput);
    }
    Ok((ca, password))
}

#[cfg(not(unix))]
fn local_fixture_inputs() -> Result<(Vec<u8>, Zeroizing<Vec<u8>>), ProbeError> {
    Err(ProbeError::LocalInput)
}

fn exchange_one_fixture_note(ca: &[u8], password: &str) -> Result<FixtureSyncRead, ProbeError> {
    FixturePasswordAttempt::begin(ca)
        .map_err(ProbeError::Prelogin)?
        .exchange_and_sync(|params, salt| {
            derive_fixture_auth(params, salt, password).map_err(|_| ())
        })
        .map_err(ProbeError::Sync)
}

fn open_synced_note(
    read: &FixtureSyncRead,
    password: &str,
) -> Result<Zeroizing<String>, ProbeError> {
    let sdk = sdk_unlock(read.unlock())?;
    open_sdk_note(&sdk, password, read.encrypted_note(), read.item_key())
}

fn run_live_fixture() -> Result<(), ProbeError> {
    let (ca, password) = local_fixture_inputs()?;
    let password_text = std::str::from_utf8(&password).map_err(|_| ProbeError::LocalInput)?;
    let wrong = if password_text == "deliberately-wrong-fixture-input" {
        "different-deliberately-wrong-fixture-input"
    } else {
        "deliberately-wrong-fixture-input"
    };
    let mut gate: SessionGate<Zeroizing<String>> = SessionGate::new();
    let rejected = gate.begin_unlock().ok_or(ProbeError::Session)?;
    let wrong_attempt = FixturePasswordAttempt::begin(&ca).map_err(ProbeError::Prelogin)?;
    match wrong_attempt
        .exchange(|params, salt| derive_fixture_auth(params, salt, wrong).map_err(|_| ()))
    {
        Err(TokenTransportError::InvalidFixtureCredentials) => {}
        Ok(_) => return Err(ProbeError::WrongPasswordUnexpectedlyAccepted),
        Err(error) => return Err(ProbeError::WrongPasswordExchange(error)),
    }
    if gate.finish_unlock(rejected, None) || gate.permit().is_some() {
        return Err(ProbeError::Session);
    }
    let attempt = gate.begin_unlock().ok_or(ProbeError::Session)?;
    let synced = exchange_one_fixture_note(&ca, password_text)?;
    let note = open_synced_note(&synced, password_text)?;
    drop(password);
    drop(synced);
    if !gate.finish_unlock(attempt, Some(note)) {
        return Err(ProbeError::Session);
    }
    // Integrity is verified by the SDK. Assert a nonempty result without
    // copying, displaying or embedding the fixture note's plaintext.
    check_and_lock(&mut gate, |note| !note.trim().is_empty())?;
    println!(
        "Synthetic fixture: credential rejection confirmed; read-only SDK note decryption passed; local lock denied the prior permit."
    );
    Ok(())
}

#[test]
fn local_password_input_is_bounded_utf8_and_keeps_meaningful_whitespace() {
    let valid = load_fixture_password(Cursor::new(b" synthetic input \r\n".as_slice())).unwrap();
    assert!(std::str::from_utf8(&valid).unwrap() == " synthetic input ");
    for input in [b"\n".as_slice(), b"secret\nother", b"secret\0", b"\xff"] {
        assert!(load_fixture_password(Cursor::new(input)).is_err());
    }
    assert!(load_fixture_password(Cursor::new(vec![b'a'; 1025])).is_err());
}

#[test]
#[ignore = "reads the private synthetic fixture inputs and contacts only the dedicated loopback server"]
fn live_synthetic_sign_in_read_one_note_then_lock() -> Result<(), ProbeError> {
    run_live_fixture()
}

#[test]
fn sdk_auth_derivation_matches_the_pinned_sdk() {
    let password = "offline-only-adapter-fixture";
    let salt = "roundtrip@deephatch.test";
    let kdf = bitwarden_crypto::Kdf::PBKDF2 {
        iterations: std::num::NonZeroU32::new(600_000).unwrap(),
    };
    let reference = bitwarden_core::key_management::MasterPasswordAuthenticationData::derive(
        password, &kdf, salt,
    )
    .unwrap();
    let reference = Zeroizing::new(reference.master_password_authentication_hash.into_bytes());
    let actual = derive_fixture_auth((0, 600_000, None, None), salt, password).unwrap();
    assert!(actual.as_slice() == reference.as_slice());
}

#[test]
fn decrypts_with_user_or_item_key_and_lock_denies_the_old_permit() {
    let password = "offline-only-adapter-fixture";
    let salt = "roundtrip@deephatch.test";
    let kdf = bitwarden_crypto::Kdf::PBKDF2 {
        iterations: std::num::NonZeroU32::new(600_000).unwrap(),
    };
    let store: KeyStore<FixtureKeyIds> = KeyStore::default();
    let mut context = store.context();
    let user_key = context.generate_symmetric_key();
    let unlock =
        MasterPasswordUnlockData::derive(password, &kdf, salt, user_key, &context).unwrap();
    let item_key = context.generate_symmetric_key();
    let wrapped_item = context
        .wrap_symmetric_key(user_key, item_key)
        .unwrap()
        .to_string();
    let expected = "public synthetic proof marker";
    let encrypted_user: EncString = expected.encrypt(&mut context, user_key).unwrap();
    let encrypted_item: EncString = expected.encrypt(&mut context, item_key).unwrap();
    drop(context);
    drop(store);
    for (encrypted, item) in [
        (encrypted_user, None),
        (encrypted_item, Some(wrapped_item.as_str())),
    ] {
        let opened = open_sdk_note(&unlock, password, &encrypted.to_string(), item).unwrap();
        assert!(verify_local_lock(opened, |note| note == expected).is_ok());
    }
}
