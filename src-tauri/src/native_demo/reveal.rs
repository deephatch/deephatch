//! Native selection and reveal projection, also exercised by the offline SDK proof.
use deephatch_core::{
    SessionPermit,
    vault_browse::{
        BrowseCollection, BrowseDetail, BrowseItemKind, BrowseSelection, RecordKind,
        UnsupportedItemKind,
    },
    vault_service::VaultService,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) fn kind_name(kind: BrowseItemKind) -> &'static str {
    match kind {
        BrowseItemKind::Record(RecordKind::Structured(schema)) => schema.wire(),
        BrowseItemKind::Record(RecordKind::SyncedLogin) => "synced_login",
        BrowseItemKind::Record(RecordKind::SampleLogin) => "sample_login",
        BrowseItemKind::Record(RecordKind::SamplePassword) => "sample_password",
        BrowseItemKind::Record(RecordKind::Card) => "card",
        BrowseItemKind::Record(RecordKind::Identity) => "identity",
        BrowseItemKind::SecureNote => "secure_note",
        BrowseItemKind::Unsupported(kind) => match kind {
            UnsupportedItemKind::Login => "login",
            UnsupportedItemKind::Card => "card",
            UnsupportedItemKind::Identity => "identity",
            UnsupportedItemKind::SshKey => "ssh_key",
            UnsupportedItemKind::Other => "other",
        },
    }
}

pub(super) fn selected(
    vault: &VaultService<(), BrowseCollection, ()>,
    permit: &SessionPermit,
    visible: &BTreeMap<String, BrowseSelection>,
    selected: Option<&str>,
    id: &str,
) -> Option<Value> {
    let selection = visible.get(selected.filter(|selected| *selected == id)?)?;
    let mut output = None;
    vault
        .publish_browse_detail(permit, selection, |detail| {
            let mut fields = Vec::new();
            let (item_id, title, kind, note) = match detail {
                BrowseDetail::Record {
                    id,
                    title,
                    kind,
                    fields: values,
                } => {
                    for (key, value) in values {
                        let Some(label) = kind.label(key) else {
                            return;
                        };
                        fields.push(json!({"label":label,"value":value}));
                    }
                    (id, title, kind_name(BrowseItemKind::Record(kind)), "")
                }
                BrowseDetail::SecureNote { id, title, notes } => (id, title, "secure_note", notes),
                BrowseDetail::Unsupported { id, title, kind } => {
                    (id, title, kind_name(BrowseItemKind::Unsupported(kind)), "")
                }
            };
            if item_id == id {
                output = Some(json!({
                    "id": id, "title": title, "kind": kind, "note": note, "fields": fields,
                }));
            }
        })
        .ok()?;
    output
}
