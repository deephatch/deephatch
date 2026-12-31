#[allow(dead_code)]
mod fixtures;
use deephatch_import_preview::{
    MAX_ARCHIVE,
    stage::{SourceId, StageError, preview_note},
};
use fixtures::{ATTRIBUTES_V3, SENTINEL_NOTES, SENTINEL_TITLE, build_1pux};
use serde_json::{Value, json};
use zip::CompressionMethod;

const ACCOUNT: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAA";
const VAULT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbb";
const ITEM: &str = "cccccccccccccccccccccccccc";
const ID: SourceId<'static> = SourceId {
    account: ACCOUNT,
    vault: VAULT,
    item: ITEM,
};

fn archive(data: &Value) -> Vec<u8> {
    pack(&data.to_string())
}
fn pack(data: &str) -> Vec<u8> {
    build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Deflated,
    )
}
fn fixture() -> Value {
    let note = json!({"uuid":ITEM,"categoryUuid":"003","state":"active","trashed":false,
        "overview":{"title":SENTINEL_TITLE},"details":{"notesPlain":SENTINEL_NOTES}});
    let mut other = note.clone();
    other["uuid"] = json!("dddddddddddddddddddddddddd");
    other["details"]["notesPlain"] = json!("sentinel-other");
    json!({"accounts":[{"attrs":{"uuid":ACCOUNT},"vaults":[{"attrs":{"uuid":VAULT,"type":"P"},"items":[other,note]}]}]})
}

#[test]
fn selects_by_scoped_identity_and_preserves_both_fields() {
    let mut data = fixture();
    let mut neighbor = data["accounts"][0]["vaults"][0].clone();
    neighbor["attrs"]["uuid"] = json!("eeeeeeeeeeeeeeeeeeeeeeeeee");
    neighbor["items"][1]["details"]["notesPlain"] = json!("other vault");
    data["accounts"][0]["vaults"]
        .as_array_mut()
        .unwrap()
        .insert(0, neighbor);
    let bytes = archive(&data);
    let pending = preview_note(&bytes, ID).unwrap();
    assert_eq!(pending.ordinal(), 4);
    let staged = pending.approve(&bytes).unwrap();
    assert!(staged.title == SENTINEL_TITLE && staged.notes == SENTINEL_NOTES);
}

#[test]
fn approval_is_explicit_and_bound_to_all_reviewed_bytes() {
    let data = fixture();
    let bytes = archive(&data);
    preview_note(&bytes, ID).unwrap().cancel();
    let mut changed = data;
    changed["accounts"][0]["vaults"][0]["items"][0]["details"]["notesPlain"] = json!("changed");
    assert!(matches!(
        preview_note(&bytes, ID)
            .unwrap()
            .approve(&archive(&changed)),
        Err(StageError::Changed)
    ));
    assert!(
        preview_note(
            &bytes,
            SourceId {
                account: VAULT,
                ..ID
            }
        )
        .is_err()
    );
    assert!(preview_note(&bytes, SourceId { vault: ITEM, ..ID }).is_err());
    assert!(preview_note(&bytes, SourceId { item: "", ..ID }).is_err());
}

fn reject(bytes: &[u8]) {
    let error = preview_note(bytes, ID).err().expect("must reject");
    let diagnostic = format!("{error:?} {error}");
    for value in [ACCOUNT, VAULT, ITEM, "sentinel"] {
        assert!(!diagnostic.contains(value));
    }
}

#[test]
fn refuses_ambiguous_identity_and_lossy_shapes() {
    for (pointer, value) in [
        ("/accounts/0/vaults/0/attrs/type", json!("S")),
        ("/accounts/0/vaults/0/items/0/uuid", json!(ITEM)),
        ("/accounts/0/vaults/0/items/1/state", json!("archived")),
        ("/accounts/0/vaults/0/items/1/trashed", json!(true)),
        ("/accounts/0/vaults/0/items/1/categoryUuid", json!("001")),
        ("/accounts/0/vaults/0/items/1/overview/title", json!(" ")),
        (
            "/accounts/0/vaults/0/items/1/details/notesPlain",
            json!("x".repeat(8193)),
        ),
    ] {
        let mut data = fixture();
        *data.pointer_mut(pointer).unwrap() = value;
        reject(&archive(&data));
    }
    for pointer in ["/accounts", "/accounts/0/vaults"] {
        let mut data = fixture();
        let list = data.pointer_mut(pointer).unwrap().as_array_mut().unwrap();
        list.push(list[0].clone());
        reject(&archive(&data));
    }
    for key in ["uuid", "overview", "details", "state", "categoryUuid"] {
        let mut data = fixture();
        data["accounts"][0]["vaults"][0]["items"][1]
            .as_object_mut()
            .unwrap()
            .remove(key);
        reject(&archive(&data));
    }
    for key in [
        "sections",
        "passwordHistory",
        "otp",
        "attachments",
        "unknown",
    ] {
        let mut data = fixture();
        data["accounts"][0]["vaults"][0]["items"][1]["details"][key] = json!([]);
        reject(&archive(&data));
    }
    reject(&pack(&fixture().to_string().replace(
        "\"notesPlain\":",
        "\"notesPlain\":\"sentinel\",\"notesPlain\":",
    )));
    reject(&pack(
        &fixture()
            .to_string()
            .replace("\"uuid\":", "\"uuid\":\"sentinel\",\"uuid\":"),
    ));
    reject(&vec![0; MAX_ARCHIVE + 1]);
    reject(b"sentinel");
}

#[test]
fn selected_item_must_be_in_the_checked_report_and_all_streams_must_validate() {
    let mut data = fixture();
    let items = data["accounts"][0]["vaults"][0]["items"]
        .as_array_mut()
        .unwrap();
    let mut neighbor = items.remove(0);
    for a in 'a'..='f' {
        for b in 'a'..='z' {
            neighbor["uuid"] = json!(format!("{}{}{}", "x".repeat(24), a, b));
            items.insert(0, neighbor.clone());
        }
    }
    reject(&archive(&data));
    let source = fixture().to_string();
    let body = b"unreferenced-sentinel";
    let mut bytes = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", source.as_bytes()),
            ("files/example", body),
        ],
        CompressionMethod::Stored,
    );
    let start = bytes
        .windows(body.len())
        .position(|window| window == body)
        .unwrap();
    bytes[start] ^= 1;
    assert!(matches!(
        preview_note(&bytes, ID),
        Err(StageError::Archive(_))
    ));
}

#[test]
fn inventory_stays_aggregate_even_for_stageable_data() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_onepux-inventory"))
        .arg("--stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&archive(&fixture()))
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success() && output.stderr.is_empty());
    let text = std::str::from_utf8(&output.stdout).unwrap();
    for value in [ACCOUNT, VAULT, ITEM, "sentinel"] {
        assert!(!text.contains(value));
    }
    let aggregate: Value = serde_json::from_str(text).unwrap();
    assert_eq!(aggregate["items"], 2);
    assert_eq!(aggregate["migrated_items"], 0);
}

#[test]
fn preserves_whitespace_and_refuses_selected_field_changes() {
    let mut data = fixture();
    let title = "  Café  ";
    let body = "  One\n\tTwo 🗒  ";
    data["accounts"][0]["vaults"][0]["items"][1]["overview"]["title"] = json!(title);
    data["accounts"][0]["vaults"][0]["items"][1]["details"]["notesPlain"] = json!(body);
    let bytes = archive(&data);
    let note = preview_note(&bytes, ID).unwrap().approve(&bytes).unwrap();
    assert!(note.title == title && note.notes == body);
    let pending = preview_note(&bytes, ID).unwrap();
    data["accounts"][0]["vaults"][0]["items"][1]["details"]["notesPlain"] = json!(body.trim());
    assert!(matches!(
        pending.approve(&archive(&data)),
        Err(StageError::Changed)
    ));
}

#[test]
fn built_in_zip_only_approves_the_selected_active_twin() {
    use deephatch_import_preview::stage::FictionalPair;
    for (ordinal, body) in [
        (1, "North route via the lighthouse."),
        (2, "South route via the gardens."),
    ] {
        let pair = FictionalPair::preview(&|title| title == "Fictional travel plan").unwrap();
        assert!(pair.collision);
        let note = pair.approve(ordinal).unwrap();
        assert!(note.title == "Fictional travel plan" && note.notes == body);
    }
    for ordinal in [0, 3, usize::MAX] {
        assert!(
            FictionalPair::preview(&|_| false)
                .unwrap()
                .approve(ordinal)
                .is_none()
        );
    }
}
