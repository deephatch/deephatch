#[allow(dead_code)]
mod fixtures;
use deephatch_import_preview::{
    sample::SessionItem,
    stage::{SourceId, StageError, preview_login},
};
use fixtures::{ATTRIBUTES_V3, build_1pux};
use serde_json::{Value, json};
use zip::CompressionMethod;

const ID: SourceId<'static> = SourceId {
    account: "AAAAAAAAAAAAAAAAAAAAAAAAAA",
    vault: "bbbbbbbbbbbbbbbbbbbbbbbbbb",
    item: "cccccccccccccccccccccccccc",
};
fn login() -> Value {
    json!({"uuid":ID.item,"categoryUuid":"001","state":"active","trashed":false,
 "overview":{"title":"Fictional Café","url":"https://lodge.example.invalid"},
 "details":{"loginFields":[{"designation":"password","fieldType":"P","value":"sentinel-λ pass"},{"designation":"username","type":"T","value":"Guest.name"}]}})
}
fn data(item: Value) -> String {
    json!({"accounts":[{"attrs":{"uuid":ID.account},"vaults":[{"attrs":{"uuid":ID.vault,"type":"P"},"items":[item]}]}]}).to_string()
}
fn zip(data: &str) -> Vec<u8> {
    build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Stored,
    )
}
#[test]
fn exact_text_requires_scoped_approval_of_unchanged_bytes() {
    let bytes = zip(&data(login()));
    let pending = preview_login(&bytes, ID).unwrap();
    assert_eq!(pending.ordinal(), 1);
    let SessionItem::Login {
        title,
        website,
        username,
        password,
    } = pending.approve(&bytes).unwrap()
    else {
        panic!("wrong type")
    };
    assert!(
        title == "Fictional Café"
            && website == "lodge"
            && username == "Guest.name"
            && password == "sentinel-λ pass"
    );
    preview_login(&bytes, ID).unwrap().cancel();
    let changed = zip(&data(login()).replace("sentinel", "changed"));
    assert!(matches!(
        preview_login(&bytes, ID).unwrap().approve(&changed),
        Err(StageError::Changed)
    ));
    assert!(
        preview_login(
            &bytes,
            SourceId {
                item: ID.vault,
                ..ID
            }
        )
        .is_err()
    );
    assert!(
        preview_login(
            &bytes,
            SourceId {
                vault: ID.item,
                ..ID
            }
        )
        .is_err()
    );
    assert!(
        preview_login(
            &bytes,
            SourceId {
                account: ID.item,
                ..ID
            }
        )
        .is_err()
    );
}
fn reject(source: &str) {
    let error = preview_login(&zip(source), ID)
        .err()
        .expect("refusal required");
    let diagnostic = format!("{error:?} {error}");
    for marker in [
        "sentinel", "lodge", "Guest", "Café", ID.account, ID.vault, ID.item,
    ] {
        assert!(!diagnostic.contains(marker));
    }
}
#[test]
fn rejects_ambiguity_unmapped_fields_and_unsafe_sites() {
    for url in [
        "https://example.invalid",
        "https://lodge.example.invalid/",
        "http://lodge.example.invalid",
        "https://lodge.example.invalid:443",
        "https://user@lodge.example.invalid",
        "https://lodge.example.invalid.evil.invalid",
        "https://Lodge.example.invalid",
    ] {
        let mut item = login();
        item["overview"]["url"] = json!(url);
        reject(&data(item));
    }
    for (key, val) in [
        ("state", json!("archived")),
        ("trashed", json!(true)),
        ("attachments", json!([])),
        ("favorite", json!(true)),
        ("categoryUuid", json!("003")),
    ] {
        let mut item = login();
        item[key] = val;
        reject(&data(item));
    }
    for key in [
        "sections",
        "otp",
        "passkey",
        "passwordHistory",
        "attachments",
        "documentAttributes",
        "notesPlain",
        "unknown",
    ] {
        let mut item = login();
        item["details"][key] = json!([]);
        reject(&data(item));
    }
    let mut item = login();
    item["overview"]["urls"] = json!([{"url":"https://lodge.example.invalid"}]);
    reject(&data(item));
    for (key, val) in [
        ("designation", "username"),
        ("type", "P"),
        ("fieldType", "T"),
        ("value", ""),
        ("value", "  "),
        ("value", "x\ny"),
        ("name", "other"),
    ] {
        let mut item = login();
        item["details"]["loginFields"][0][key] = json!(val);
        reject(&data(item));
    }
    let mut item = login();
    item["details"]["loginFields"].as_array_mut().unwrap().pop();
    reject(&data(item));
    reject(&data(login()).replace(
        "\"designation\":",
        "\"designation\":\"password\",\"designation\":",
    ));
    reject(&data(login()).replace("\"type\":\"P\"", "\"type\":\"S\""));
}

#[test]
fn built_in_login_has_its_own_collision_and_blocks_history() {
    use deephatch_import_preview::stage::FictionalArchive;
    let preview = FictionalArchive::preview(&|title| title == "Fictional lodge Login").unwrap();
    assert!(preview.login_collision && !preview.note_collision);
    let SessionItem::Login {
        title,
        website,
        username,
        password,
    } = preview.approve(4).unwrap()
    else {
        panic!("wrong type")
    };
    assert!(
        title == "Fictional lodge Login"
            && website == "lodge"
            && username == "guest.sample"
            && password == "lodge-demo-only"
    );
    let preview = FictionalArchive::preview(&|title| title == "Fictional travel plan").unwrap();
    assert!(!preview.login_collision && preview.note_collision);
    assert!(preview.approve(5).is_none());
}
