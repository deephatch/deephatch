//! Local proof only. Fixed inputs, no copied credentials in arguments or logs.
#![cfg(all(unix, feature = "live-synthetic-collection"))]

use std::{
    env,
    fs::{self, File},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_browse::{BrowseCollection, BrowseDetail, RecordKind},
    vault_service::VaultService,
};
use deephatch_fixture_prelogin::MAX_FIXTURE_CA_BYTES;
use deephatch_synthetic_client::{MultiError, unlock_multi};
use serde_json::Value;
use zeroize::Zeroizing;

struct NoClipboard;
impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        panic!("unexpected clipboard ownership");
    }
}

fn read_private(path: &Path, limit: usize) -> Option<Zeroizing<Vec<u8>>> {
    if fs::canonicalize(path).ok()? != path {
        return None;
    }
    let expected = path.symlink_metadata().ok()?;
    if !expected.is_file() || expected.mode() & 0o077 != 0 || expected.nlink() != 1 {
        return None;
    }
    let file = File::open(path).ok()?;
    let actual = file.metadata().ok()?;
    if (actual.dev(), actual.ino()) != (expected.dev(), expected.ino()) {
        return None;
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(limit + 1));
    file.take((limit + 1) as u64).read_to_end(&mut bytes).ok()?;
    (1..=limit).contains(&bytes.len()).then_some(bytes)
}

#[test]
#[ignore = "uses private local synthetic inputs and only the disposable multi-item fixture"]
fn live_multi_roundtrip() {
    assert!(env::var_os("DEEPHATCH_RUN_LIVE_MULTI").as_deref() == Some("1".as_ref()));
    let root = PathBuf::from(env::var_os("HOME").expect("local home required"))
        .join(".local/state/deephatch/vaultwarden-multi");
    let ca = read_private(&root.join("tls/ca.crt"), MAX_FIXTURE_CA_BYTES).expect("fixture CA");
    let bytes = read_private(&root.join("password"), 1025).expect("fixture password file");
    let password = std::str::from_utf8(&bytes).expect("synthetic password encoding");
    let password = password.strip_suffix('\n').unwrap_or(password);
    let wrong = "intentionally-wrong-synthetic-input";
    assert!(wrong != password);
    assert_eq!(
        unlock_multi(&ca, wrong).err(),
        Some(MultiError::InvalidCredentials)
    );
    let mut vault: VaultService<(), BrowseCollection, ()> = VaultService::new();
    let attempt = vault.begin_unlock().unwrap();
    let snapshot = unlock_multi(&ca, password).expect("synthetic sign-in and sync");
    drop(bytes);
    assert!(vault.finish_unlock(attempt, Some(())));
    let permit = vault.permit().unwrap();
    assert!(vault.complete_sync(&permit, snapshot));

    let mut expected: Vec<Value> = serde_json::from_str(include_str!(
        "../../../dev/vaultwarden/synthetic-dataset.json"
    ))
    .unwrap();
    let mut rows = Vec::new();
    vault
        .publish_browse_summaries(&permit, |summaries| {
            rows.extend(summaries.iter().map(|row| {
                (
                    row.id.to_owned(),
                    row.title.to_owned(),
                    row.selection.clone(),
                )
            }));
        })
        .unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row_id, row_title, selection) in rows.iter().rev() {
        vault
            .publish_browse_detail(&permit, selection, |detail| {
                let (id, title, kind, notes) = match detail {
                    BrowseDetail::SecureNote { id, title, notes } => {
                        (id, title, "secure_note", Some(notes))
                    }
                    BrowseDetail::Record {
                        fields,
                        id,
                        title,
                        kind: RecordKind::Card,
                    } if fields.is_empty() => (id, title, "card", None),
                    BrowseDetail::Record {
                        fields,
                        id,
                        title,
                        kind: RecordKind::Identity,
                    } if fields.is_empty() => (id, title, "identity", None),
                    _ => panic!("unexpected synthetic type"),
                };
                assert!(row_id == id && row_title == title);
                let index = expected
                    .iter()
                    .position(|item| {
                        item["kind"] == kind
                            && item["title"] == title
                            && item["notes"].as_str() == notes
                    })
                    .expect("synthetic detail mismatch");
                expected.swap_remove(index);
            })
            .unwrap();
    }
    assert!(expected.is_empty());
    vault.lock(&mut NoClipboard);
    assert!(vault.permit().is_none());
    assert!(
        vault
            .publish_browse_detail(&permit, &rows[0].2, |_| ())
            .is_err()
    );
}
