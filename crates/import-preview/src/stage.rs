//! Explicit, native-only rehearsal on fictional version 3 bytes.
//! Keep source IDs and staged fields out of reports, logs and the renderer.
use crate::{
    CandidateTarget, FieldCandidate, LossCode, PreviewError, checked_plan, sample::SessionNote,
    schema::Object,
};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{collections::BTreeSet, fmt};

/// Exact synthetic identifiers supplied by the native caller, never a title.
#[derive(Clone, Copy)]
pub struct SourceId<'a> {
    pub account: &'a str,
    pub vault: &'a str,
    pub item: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StageError {
    Archive(PreviewError),
    Unsupported,
    Changed,
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Item staging refused: {self:?}")
    }
}
impl std::error::Error for StageError {}

/// No serialization, cloning or diagnostic rendering. Dropping cancels.
#[must_use]
pub struct PendingNote<'a> {
    reviewed: &'a [u8],
    ordinal: usize,
    note: SessionNote,
}

impl PendingNote<'_> {
    /// Position in this archive only, never a key for a later import.
    pub fn ordinal(&self) -> usize {
        self.ordinal
    }

    pub fn cancel(self) {}

    /// Consume one decision. Changed inputs always require a new preview.
    pub fn approve(self, current: &[u8]) -> Result<SessionNote, StageError> {
        if self.reviewed != current {
            return Err(StageError::Changed);
        }
        Ok(self.note)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export<'a> {
    #[serde(borrow)]
    accounts: Vec<Object<Account<'a>>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Account<'a> {
    #[serde(borrow)]
    attrs: Object<AccountAttrs<'a>>,
    vaults: Vec<Object<Vault<'a>>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vault<'a> {
    #[serde(borrow)]
    attrs: Object<VaultAttrs<'a>>,
    items: Vec<&'a RawValue>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VaultAttrs<'a> {
    uuid: &'a str,
    r#type: &'a str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AccountAttrs<'a> {
    uuid: &'a str,
}
#[derive(Deserialize)]
struct Identity<'a> {
    uuid: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Note<'a> {
    uuid: &'a str,
    category_uuid: &'a str,
    state: &'a str,
    #[serde(default)]
    trashed: bool,
    overview: Object<Overview>,
    details: Object<Details>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overview {
    title: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Details {
    notes_plain: String,
}

fn unique<'a>(ids: &mut BTreeSet<&'a str>, id: &'a str, upper: bool) -> Result<(), StageError> {
    if id.len() != 26
        || !id.bytes().all(|b| {
            matches!(b, b'2'..=b'7')
                || if upper {
                    b.is_ascii_uppercase()
                } else {
                    b.is_ascii_lowercase()
                }
        })
        || !ids.insert(id)
    {
        return Err(StageError::Unsupported);
    }
    Ok(())
}

fn locate<'a>(data: &'a [u8], id: SourceId<'_>) -> Result<(usize, &'a RawValue), StageError> {
    let Object(export): Object<Export<'_>> =
        serde_json::from_slice(data).map_err(|_| StageError::Unsupported)?;
    let mut accounts = BTreeSet::new();
    let mut ordinal = 0;
    let mut selected = None;
    for Object(account) in export.accounts {
        unique(&mut accounts, account.attrs.0.uuid, true)?;
        let mut vaults = BTreeSet::new();
        for Object(vault) in account.vaults {
            unique(&mut vaults, vault.attrs.0.uuid, false)?;
            let mut items = BTreeSet::new();
            for raw in vault.items {
                ordinal += 1;
                let Object(item): Object<Identity<'_>> =
                    serde_json::from_str(raw.get()).map_err(|_| StageError::Unsupported)?;
                unique(&mut items, item.uuid, false)?;
                if account.attrs.0.uuid == id.account
                    && vault.attrs.0.uuid == id.vault
                    && vault.attrs.0.r#type == "P"
                    && item.uuid == id.item
                {
                    selected = Some((ordinal, raw));
                }
            }
        }
    }
    selected.ok_or(StageError::Unsupported)
}

/// Validate all streams and the selected record. Never select by ordinal or title.
/// The caller must retain the original immutable archive until the decision.
pub fn preview_note<'a>(bytes: &'a [u8], id: SourceId<'_>) -> Result<PendingNote<'a>, StageError> {
    use StageError::Unsupported;
    let (report, data) = checked_plan(bytes).map_err(StageError::Archive)?;
    let (ordinal, raw) = locate(&data, id)?;
    let row = report
        .items
        .iter()
        .find(|row| row.ordinal == ordinal)
        .ok_or(Unsupported)?;
    // Inventory treats uuid as unmapped. Here it is the exact source key.
    // The closed decoder below forbids every other extra item or field.
    if row.target != Some(CandidateTarget::SecureNote)
        || row.candidates.count(FieldCandidate::Title) != 1
        || row.candidates.count(FieldCandidate::NoteText) != 1
        || row.losses.iter().count() != 1
        || row.losses.count(LossCode::UnmappedItemField) != 1
    {
        return Err(Unsupported);
    }
    let Object(note): Object<Note<'_>> =
        serde_json::from_str(raw.get()).map_err(|_| Unsupported)?;
    let title = note.overview.0.title;
    let notes = note.details.0.notes_plain;
    if note.uuid != id.item
        || note.category_uuid != "003"
        || note.state != "active"
        || note.trashed
        || title.trim().is_empty()
        || title.len() > 128
        || title.chars().any(char::is_control)
        || notes.trim().is_empty()
        || notes.len() > 8192
        || notes
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(Unsupported);
    }
    Ok(PendingNote {
        reviewed: bytes,
        ordinal,
        note: SessionNote { title, notes },
    })
}

/// Built-in ZIP only. Retain a checked decision for each eligible row until
/// exactly one is explicitly selected. No caller-supplied bytes or identifiers.
pub struct FictionalPair {
    pub collision: bool,
    decisions: [PendingNote<'static>; 2],
}

impl FictionalPair {
    pub fn preview(matches: &dyn Fn(&str) -> bool) -> Option<Self> {
        let bytes = fictional_bytes()?;
        let report = crate::plan_1pux(bytes).ok()?;
        if report.items.len() != 5
            || report.items[4].target != Some(CandidateTarget::Login)
            || report.items[4]
                .losses
                .count(LossCode::PasswordHistoryDeferred)
                != 1
            || report.omitted != 0
            || report.items[2].losses.count(LossCode::NonActiveItem) != 1
        {
            return None;
        }
        let decision = |item| {
            preview_note(
                bytes,
                SourceId {
                    account: "AAAAAAAAAAAAAAAAAAAAAAAAAA",
                    vault: "bbbbbbbbbbbbbbbbbbbbbbbbbb",
                    item,
                },
            )
            .ok()
        };
        let first = decision("cccccccccccccccccccccccccc")?;
        let second = decision("dddddddddddddddddddddddddd")?;
        if first.ordinal() != 1 || second.ordinal() != 2 || first.note.title != second.note.title {
            return None;
        }
        Some(Self {
            collision: matches(&first.note.title),
            decisions: [first, second],
        })
    }

    pub fn approve(self, ordinal: usize) -> Option<SessionNote> {
        self.decisions
            .into_iter()
            .find(|note| note.ordinal() == ordinal)?
            .approve(fictional_bytes()?)
            .ok()
    }
}

fn fictional_bytes() -> Option<&'static [u8]> {
    static ZIP: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    ZIP.get_or_init(|| {
        crate::sample::archive_bytes(include_bytes!("sample/archived-notes.json")).ok()
    })
    .as_deref()
}

mod login;
pub use login::{FictionalArchive, PendingLogin, preview_login};
