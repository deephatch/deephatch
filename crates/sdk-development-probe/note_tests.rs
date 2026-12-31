//! Synthetic Secure Note field-level SDK round trip only. No vault or transport.
use bitwarden_core::key_management::{KeySlotIds, SymmetricKeySlotId};
use bitwarden_crypto::{CompositeEncryptable, Decryptable, KeyStore, KeyStoreContext};
use bitwarden_vault::{Cipher, CipherView, EncryptMode};
use serde_json::{Value, json};

const EDIT: &str = "Updated synthetic body\n東京 🐣";

fn fixture() -> CipherView {
    serde_json::from_value(json!({
        "id":"00000000-0000-4000-8000-000000000001",
        "folderId":"00000000-0000-4000-8000-000000000002",
        "collectionIds":[], "type":2, "secureNote":{"type":0},
        "name":"Synthetic title", "notes":"Original synthetic body",
        "favorite":true, "reprompt":1, "organizationUseTotp":false,
        "edit":true, "viewPassword":true,
        "attachments":[], "attachmentDecryptionFailures":[],
        "fields":[
            {"name":"Sample text", "value":"Blue marker", "type":0},
            {"name":"Sample hidden", "value":"Fictional marker", "type":1}
        ],
        "creationDate":"2025-01-01T00:00:00Z",
        "revisionDate":"2025-01-02T03:04:05.123Z"
    }))
    .unwrap_or_else(|_| panic!("invalid synthetic fixture"))
}

fn seal(
    view: CipherView,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<Vec<u8>> {
    let cipher: Cipher = EncryptMode::Legacy(view).encrypt_composite(ctx, key).ok()?;
    serde_json::to_vec(&serde_json::to_value(cipher).ok()?).ok()
}

fn checked_open(
    bytes: &[u8],
    expected: &CipherView,
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<CipherView> {
    if bytes.len() > 8192 {
        return None;
    }
    let wire: Value = serde_json::from_slice(bytes).ok()?;
    // Accept only this probe's own compact JSON, including unique keys. Check
    // before SDK decoding can normalize the note subtype or discard extensions.
    let keys = [
        "id",
        "folderId",
        "collectionIds",
        "type",
        "secureNote",
        "name",
        "notes",
        "key",
        "favorite",
        "reprompt",
        "organizationUseTotp",
        "edit",
        "viewPassword",
        "attachments",
        "fields",
        "creationDate",
        "revisionDate",
    ];
    if serde_json::to_vec(&wire).ok()? != bytes
        || wire.as_object()?.len() != keys.len()
        || !keys.iter().all(|k| wire.get(k).is_some())
        || wire["secureNote"] != json!({"type":0})
        || wire["type"] != 2
        || wire["attachments"] != json!([])
        || wire["collectionIds"] != json!([])
    {
        return None;
    }
    let cipher: Cipher = serde_json::from_value(wire.clone()).ok()?;
    if serde_json::to_value(&cipher).ok()? != wire {
        return None;
    }
    let opened: CipherView = cipher.decrypt(ctx, key).ok()?;
    // The SDK can turn a field decryption failure into absence. Compare the
    // whole view to an independent known fixture before allowing any edit.
    let mut baseline = expected.clone();
    if baseline.key.is_none() {
        baseline.key = Some(opened.key.clone()?);
    }
    (opened == baseline).then_some(opened)
}

fn edit(
    bytes: &[u8],
    ctx: &mut KeyStoreContext<KeySlotIds>,
    key: SymmetricKeySlotId,
) -> Option<Vec<u8>> {
    let mut view = checked_open(bytes, &fixture(), ctx, key)?;
    view.notes = Some(EDIT.into());
    seal(view, ctx, key)
}

#[test]
fn sdk_body_edit_preserves_complete_supported_note() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let before = seal(fixture(), &mut ctx, key).expect("first encryption failed");
    let mut expected = checked_open(&before, &fixture(), &mut ctx, key).expect("first read failed");
    let after = edit(&before, &mut ctx, key).expect("body edit failed");
    expected.notes = Some(EDIT.into());
    let restored = checked_open(&after, &expected, &mut ctx, key).expect("second read failed");
    assert!(restored == expected);
    for bytes in [&before, &after] {
        let wire = std::str::from_utf8(bytes).unwrap_or_else(|_| panic!("invalid generated JSON"));
        for marker in [
            "Synthetic title",
            "Original synthetic body",
            "Updated synthetic body",
            "Sample text",
            "Blue marker",
            "Sample hidden",
            "Fictional marker",
        ] {
            assert!(!wire.contains(marker));
        }
    }
}

#[test]
fn incompatible_note_never_reaches_reencryption() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let other = ctx.generate_symmetric_key();
    let bytes = seal(fixture(), &mut ctx, key).expect("first encryption failed");
    assert!(edit(&bytes, &mut ctx, key).is_some());
    assert!(edit(&bytes, &mut ctx, other).is_none());
    let wire: Value = serde_json::from_slice(&bytes).expect("invalid generated JSON");
    // A readable title must not hide a field encrypted for a different item.
    let unrelated = seal(fixture(), &mut ctx, other).expect("fixture encryption failed");
    let other_wire: Value = serde_json::from_slice(&unrelated).expect("invalid generated JSON");
    let mut mixed = wire.clone();
    mixed["fields"][1]["value"] = other_wire["fields"][1]["value"].clone();
    let mixed = serde_json::to_vec(&mixed).expect("invalid test mutation");
    assert!(edit(&mixed, &mut ctx, key).is_none());
    for change in [
        |v: &mut Value| v["future"] = json!(true),
        |v: &mut Value| v["secureNote"]["future"] = json!({"opaque":false}),
        |v: &mut Value| v["secureNote"]["type"] = json!(1),
        |v: &mut Value| v["secureNote"]["type"] = json!(false),
        |v: &mut Value| v["fields"][0]["future"] = json!(null),
        |v: &mut Value| v["fields"][0]["value"] = v["fields"][1]["value"].clone(),
        |v: &mut Value| v["notes"] = v["name"].clone(),
        |v: &mut Value| v["data"] = json!({"opaque":true}),
        |v: &mut Value| v["edit"] = json!(false),
        |v: &mut Value| v["favorite"] = json!(false),
        |v: &mut Value| v["attachments"] = json!([{}]),
    ] {
        let mut changed = wire.clone();
        change(&mut changed);
        let altered = serde_json::to_vec(&changed).expect("invalid test mutation");
        assert!(edit(&altered, &mut ctx, key).is_none());
    }
    let mut duplicate = br#"{"secureNote":{"future":true},"#.to_vec();
    duplicate.extend_from_slice(&bytes[1..]);
    assert!(edit(&duplicate, &mut ctx, key).is_none());
}

#[path = "note_copy_tests.rs"]
mod copy_tests;

#[path = "note_editor_tests.rs"]
mod editor_tests;
