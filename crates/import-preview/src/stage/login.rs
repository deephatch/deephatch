//! Closed synthetic shape. Never infer a designation from a field hint.
use super::{FictionalPair, SourceId, StageError, fictional_bytes, locate};
use crate::{
    CandidateTarget, FieldCandidate, LossCode, checked_plan,
    sample::{SessionItem, records},
    schema::Object,
};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Login<'a> {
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
    url: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Details {
    login_fields: [Object<Field>; 2],
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    designation: String,
    #[serde(rename = "type", alias = "fieldType")]
    hint: String,
    value: String,
}

/// One native decision, with no diagnostic, serialization or clone support.
#[must_use]
pub struct PendingLogin<'a> {
    reviewed: &'a [u8],
    ordinal: usize,
    login: SessionItem,
}
impl PendingLogin<'_> {
    pub fn ordinal(&self) -> usize {
        self.ordinal
    }
    pub fn cancel(self) {}
    pub fn approve(self, current: &[u8]) -> Result<SessionItem, StageError> {
        if current != self.reviewed {
            return Err(StageError::Changed);
        }
        Ok(self.login)
    }
}

/// Only for in-memory synthetic rehearsals. The website is represented by
/// its exact inert label, as required by the native sample record builder.
pub fn preview_login<'a>(
    bytes: &'a [u8],
    id: SourceId<'_>,
) -> Result<PendingLogin<'a>, StageError> {
    use StageError::Unsupported;
    let (report, data) = checked_plan(bytes).map_err(StageError::Archive)?;
    let (ordinal, raw) = locate(&data, id)?;
    let row = report
        .items
        .iter()
        .find(|row| row.ordinal == ordinal)
        .ok_or(Unsupported)?;
    // Only UUID (identity) and the one primary URL are accounted for here.
    if row.target != Some(CandidateTarget::Login)
        || [
            FieldCandidate::Title,
            FieldCandidate::LoginUsername,
            FieldCandidate::LoginPassword,
        ]
        .iter()
        .any(|&field| row.candidates.count(field) != 1)
        || row.losses.iter().count() != 2
        || row.losses.count(LossCode::UnmappedItemField) != 1
        || row.losses.count(LossCode::UnmappedOverviewField) != 1
    {
        return Err(Unsupported);
    }
    let Object(item): Object<Login<'_>> =
        serde_json::from_str(raw.get()).map_err(|_| Unsupported)?;
    if item.uuid != id.item || item.category_uuid != "001" || item.state != "active" || item.trashed
    {
        return Err(Unsupported);
    }
    let [Object(a), Object(b)] = item.details.0.login_fields;
    let (user, password) = match (a.designation.as_str(), b.designation.as_str()) {
        ("username", "password") => (a, b),
        ("password", "username") => (b, a),
        _ => return Err(Unsupported),
    };
    if !matches!(user.hint.as_str(), "T" | "E") || password.hint != "P" {
        return Err(Unsupported);
    }
    let login = records::login(
        item.overview.0.title,
        item.overview.0.url,
        user.value,
        password.value,
    )
    .map_err(|_| Unsupported)?;
    Ok(PendingLogin {
        reviewed: bytes,
        ordinal,
        login,
    })
}

/// The desktop adapter can request only this embedded archive.
pub struct FictionalArchive {
    notes: FictionalPair,
    login: PendingLogin<'static>,
    pub note_collision: bool,
    pub login_collision: bool,
}
impl FictionalArchive {
    pub fn preview(matches: &dyn Fn(&str) -> bool) -> Option<Self> {
        let notes = FictionalPair::preview(matches)?;
        let login = preview_login(
            fictional_bytes()?,
            SourceId {
                account: "AAAAAAAAAAAAAAAAAAAAAAAAAA",
                vault: "bbbbbbbbbbbbbbbbbbbbbbbbbb",
                item: "ffffffffffffffffffffffffff",
            },
        )
        .ok()?;
        let SessionItem::Login { title, .. } = &login.login else {
            return None;
        };
        if login.ordinal() != 4 {
            return None;
        }
        Some(Self {
            note_collision: notes.collision,
            login_collision: matches(title),
            notes,
            login,
        })
    }
    pub fn approve(self, ordinal: usize) -> Option<SessionItem> {
        if ordinal == self.login.ordinal() {
            self.login.approve(fictional_bytes()?).ok()
        } else {
            self.notes.approve(ordinal).map(SessionItem::SecureNote)
        }
    }
}
