//! Only the parent retains the temporary wrapping key across child processes.
use super::*;
use bitwarden_crypto::{
    EncString, PrimitiveEncryptable, SymmetricCryptoKey, SymmetricKeyAlgorithm,
};
use std::{
    fs::{self, DirBuilder, File},
    io::{IsTerminal, Read, Write},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
};

const ORIGINAL: &str = "original.enc";
const COPY: &str = "copy.enc";
const MODE: &str = "DEEPHATCH_SYNTHETIC_NOTE_CHILD";
const COPY_EXIT: i32 = 71;
const READ_EXIT: i32 = 72;

struct Sandbox(PathBuf);

impl Sandbox {
    fn create() -> Self {
        let path = std::env::temp_dir().join(format!("dh-synthetic-note-{}", process::id()));
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&path).expect("exclusive test directory");
        Self(path)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        for name in [ORIGINAL, COPY, "retry.enc"] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn expected(copy: bool) -> CipherView {
    let mut view = fixture();
    view.name = "同じ題名 🐣".into();
    if copy {
        view.id = Some(
            serde_json::from_value(json!("00000000-0000-4000-8000-000000000003"))
                .expect("synthetic ID"),
        );
        view.notes = Some(EDIT.into());
    }
    view
}

// An outer SDK envelope keeps even serialized Cipher metadata off disk.
fn envelope(
    view: CipherView,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<String> {
    let wire = String::from_utf8(seal(view, ctx, key)?).ok()?;
    let outer: EncString = wire.as_str().encrypt(ctx, key).ok()?;
    Some(outer.to_string())
}

fn reopen(
    path: &Path,
    expected: &CipherView,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<CipherView> {
    let mut bytes = String::new();
    File::open(path)
        .ok()?
        .take(16385)
        .read_to_string(&mut bytes)
        .ok()?;
    if bytes.len() > 16384 {
        return None;
    }
    let outer: EncString = bytes.parse().ok()?;
    let wire: String = outer.decrypt(ctx, key).ok()?;
    checked_open(wire.as_bytes(), expected, ctx, key)
}

#[derive(Default)]
struct Publication {
    attempted: bool,
}

#[derive(PartialEq)]
enum Receipt {
    Acknowledged,
    SyncedWithoutAcknowledgement,
}

#[derive(PartialEq)]
enum Failure {
    Consumed,
    Create(std::io::ErrorKind),
    Write,
    Sync,
}

impl Publication {
    fn publish(
        &mut self,
        path: &Path,
        sealed: &str,
        acknowledge: bool,
    ) -> Result<Receipt, Failure> {
        self.once(acknowledge, || {
            let mut file = File::create_new(path).map_err(|e| Failure::Create(e.kind()))?;
            file.write_all(sealed.as_bytes())
                .map_err(|_| Failure::Write)?;
            file.sync_all().map_err(|_| Failure::Sync)
        })
    }

    // Consume even on I/O failure or loss of the success signal. Never truncate.
    fn once(
        &mut self,
        acknowledge: bool,
        write_and_sync: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<Receipt, Failure> {
        if std::mem::replace(&mut self.attempted, true) {
            return Err(Failure::Consumed);
        }
        write_and_sync()?;
        Ok(if acknowledge {
            Receipt::Acknowledged
        } else {
            Receipt::SyncedWithoutAcknowledgement
        })
    }
}

#[test]
fn io_failures_never_simulate_a_synced_copy_or_allow_retries() {
    for fail_sync in [false, true] {
        for acknowledge in [false, true] {
            let mut publication = Publication::default();
            let result = publication.once(acknowledge, || {
                Err(if fail_sync {
                    Failure::Sync
                } else {
                    Failure::Write
                })
            });
            assert!(matches!(
                (fail_sync, result),
                (false, Err(Failure::Write)) | (true, Err(Failure::Sync))
            ));
            assert!(
                publication.once(true, || panic!("unexpected retry")) == Err(Failure::Consumed)
            );
        }
    }
}

fn child(directory: &Path, mode: &str, key: &SymmetricCryptoKey, status: i32) {
    let mut worker = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--ignored",
            "--exact",
            "note_tests::copy_tests::offline_note_child",
        ])
        .env(MODE, mode)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start isolated note process");
    let sent = worker
        .stdin
        .take()
        .unwrap()
        .write_all(key.to_base64().to_string().as_bytes());
    let result = worker.wait().expect("join isolated note process");
    assert!(sent.is_ok() && result.code() == Some(status));
}

#[test]
#[ignore = "invoked by the parent with a private directory and a synthetic key pipe"]
fn offline_note_child() {
    let Ok(mode) = std::env::var(MODE) else {
        return;
    };
    assert!(!std::io::stdin().is_terminal());
    let directory = std::env::current_dir().expect("fixture directory");
    assert!(
        directory
            .file_name()
            .and_then(|v| v.to_str())
            .is_some_and(|v| v.starts_with("dh-synthetic-note-"))
    );
    let mut encoded = String::new();
    std::io::stdin()
        .take(89)
        .read_to_string(&mut encoded)
        .expect("read fixture pipe");
    assert!(encoded.len() == 88);
    let root =
        SymmetricCryptoKey::try_from(encoded).unwrap_or_else(|_| panic!("invalid fixture key"));
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.add_local_symmetric_key(root);
    let source = reopen(Path::new(ORIGINAL), &expected(false), &mut ctx, key).expect("source read");
    match mode.as_str() {
        "copy" => {
            let mut copy = source;
            copy.id = expected(true).id;
            copy.notes = Some(EDIT.into());
            copy.key = None; // Ask the SDK to generate a distinct item key.
            let sealed = envelope(copy, &mut ctx, key).expect("copy encryption");
            let mut publication = Publication::default();
            assert!(
                publication.publish(Path::new(COPY), &sealed, false)
                    == Ok(Receipt::SyncedWithoutAcknowledgement)
            );
            // An ambiguous result cannot be retried, even with a fresh name.
            assert!(
                publication.publish(Path::new("retry.enc"), &sealed, true)
                    == Err(Failure::Consumed)
            );
            process::exit(COPY_EXIT);
        }
        "verify" => {
            let copy = reopen(Path::new(COPY), &expected(true), &mut ctx, key).expect("copy read");
            assert!(source.id != copy.id && source.name == copy.name);
            assert!(source.key.is_some() && copy.key.is_some() && source.key != copy.key);
            process::exit(READ_EXIT);
        }
        _ => panic!("invalid fixture step"),
    }
}

#[test]
fn encrypted_copy_survives_restart_without_overwriting_or_retrying() {
    let directory = Sandbox::create();
    let root = SymmetricCryptoKey::make(SymmetricKeyAlgorithm::Aes256CbcHmac);
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.add_local_symmetric_key(root.clone());
    let original = directory.0.join(ORIGINAL);
    let sealed = envelope(expected(false), &mut ctx, key).expect("source encryption");
    assert!(Publication::default().publish(&original, &sealed, true) == Ok(Receipt::Acknowledged));
    let wrong = ctx.generate_symmetric_key();
    assert!(reopen(&original, &expected(false), &mut ctx, wrong).is_none());
    let different = envelope(expected(true), &mut ctx, key).expect("alternate encryption");
    let mut collision = Publication::default();
    assert!(
        collision.publish(&original, &different, true)
            == Err(Failure::Create(std::io::ErrorKind::AlreadyExists))
    );
    assert!(
        collision.publish(&directory.0.join("retry.enc"), &different, true)
            == Err(Failure::Consumed)
    );
    assert!(fs::read(&original).unwrap() == sealed.as_bytes());
    child(&directory.0, "copy", &root, COPY_EXIT);
    assert!(fs::read(&original).unwrap() == sealed.as_bytes());
    let copy = fs::read(directory.0.join(COPY)).expect("copy ciphertext");
    assert!(reopen(&original, &expected(true), &mut ctx, key).is_none());
    assert!(reopen(&directory.0.join(COPY), &expected(false), &mut ctx, key).is_none());
    for _ in 0..2 {
        child(&directory.0, "verify", &root, READ_EXIT);
        assert!(fs::read(&original).unwrap() == sealed.as_bytes());
        assert!(fs::read(directory.0.join(COPY)).unwrap() == copy);
        assert!(fs::read_dir(&directory.0).unwrap().count() == 2);
    }
}
