//! Two fixed, offline examples. No caller-supplied export bytes or file paths.
use crate::{
    CandidateTarget, FieldCandidate, LossCode, PreviewError, plan_1pux,
    schema::{self, Object},
};
use serde::{Deserialize, de::IgnoredAny};
use std::io::{Cursor, Write};
use zip::{
    CompressionMethod,
    write::{SimpleFileOptions, ZipWriter},
};

const ONE: &[u8] = include_bytes!("onepassword.json");
const BITWARDEN: &[u8] = include_bytes!("bitwarden.json");
const INVALID: PreviewError = PreviewError::InvalidExportData;
const MAX_BYTES: usize = 16 * 1024;
const MAX_ITEMS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    OnePassword,
    Bitwarden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    SecureNote,
    Login,
    Card,
    Identity,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapping {
    Login,
    SecureNote,
    Card,
    Identity,
    Review,
    Unsupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Omission {
    Passkey,
    Totp,
    Hotp,
    Credentials,
    CustomFields,
    History,
    Files,
    Inactive,
    UnsupportedType,
}

/// One row per item, in source order. Reasons count affected items, not fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub ordinal: usize,
    pub kind: Kind,
    pub mapping: Mapping,
    pub omissions: Vec<Omission>,
}

/// Only for explicit session import. Never log, serialize or persist this value.
pub struct SessionNote {
    pub title: String,
    pub notes: String,
}

pub(crate) mod records;
pub use records::SessionItem;

#[derive(Default)]
struct Plan {
    rows: Vec<Row>,
    eligible: Vec<(usize, SessionItem)>,
}

impl Plan {
    fn add(
        &mut self,
        kind: Kind,
        mut omissions: Vec<Omission>,
        candidate: Option<SessionItem>,
    ) -> Result<(), PreviewError> {
        let mapping = if let Some(item) = candidate {
            let mapping = match (&item, kind) {
                (SessionItem::SecureNote(note), Kind::SecureNote)
                    if !note.title.trim().is_empty()
                        && note.title.len() <= 128
                        && !note.notes.trim().is_empty()
                        && note.notes.len() <= 4096
                        && !note
                            .title
                            .chars()
                            .chain(note.notes.chars())
                            .any(char::is_control) =>
                {
                    Mapping::SecureNote
                }
                (SessionItem::Login { .. }, Kind::Login) if self.rows.len() == 6 => Mapping::Login,
                (SessionItem::Card { .. }, Kind::Card) => Mapping::Card,
                (SessionItem::Identity { .. }, Kind::Identity) => Mapping::Identity,
                _ => return Err(INVALID),
            };
            if !omissions.is_empty() || self.rows.iter().any(|row| row.mapping == mapping) {
                return Err(INVALID);
            }
            self.eligible.push((self.rows.len() + 1, item));
            mapping
        } else {
            match kind {
                Kind::SecureNote if omissions.is_empty() => return Err(INVALID),
                Kind::Login | Kind::SecureNote => Mapping::Review,
                _ => {
                    omissions.push(Omission::UnsupportedType);
                    Mapping::Unsupported
                }
            }
        };
        self.rows.push(Row {
            ordinal: self.rows.len() + 1,
            kind,
            mapping,
            omissions,
        });
        Ok(())
    }
}

fn plan(source: Source) -> Result<Plan, PreviewError> {
    match source {
        Source::OnePassword => onepassword(ONE),
        Source::Bitwarden => bitwarden(BITWARDEN),
    }
}

/// Returns fixed codes only. No credentials, item identifiers or free text.
pub fn preview(source: Source) -> Result<Vec<Row>, PreviewError> {
    Ok(plan(source)?.rows)
}

/// Compare only eligible titles in the native caller. The result retains no
/// titles or values, and the comparison never sees credentials or record IDs.
pub fn preview_with_matches(
    source: Source,
    matches: impl Fn(&str) -> bool,
) -> Result<Vec<(Row, bool)>, PreviewError> {
    let Plan { rows, eligible } = plan(source)?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let collision = eligible.iter().any(|(ordinal, item)| {
                if *ordinal != row.ordinal {
                    return false;
                }
                matches(match item {
                    SessionItem::SecureNote(note) => &note.title,
                    SessionItem::Login { title, .. }
                    | SessionItem::Identity { title, .. }
                    | SessionItem::Card { title, .. } => title,
                })
            });
            (row, collision)
        })
        .collect())
}

/// Revalidate the same built-in fixture. Require exactly one unambiguous note.
pub fn session_note(source: Source) -> Result<SessionNote, PreviewError> {
    plan(source)?
        .eligible
        .into_iter()
        .find_map(|(_, item)| match item {
            SessionItem::SecureNote(note) => Some(note),
            _ => None,
        })
        .ok_or(INVALID)
}

/// Resolve only an eligible 1-based row from the same built-in source.
pub fn session_item(source: Source, ordinal: usize) -> Result<SessionItem, PreviewError> {
    plan(source)?
        .eligible
        .into_iter()
        .find_map(|(index, item)| (index == ordinal).then_some(item))
        .ok_or(INVALID)
}

fn preflight(bytes: &[u8]) -> Result<(), PreviewError> {
    if bytes.len() > MAX_BYTES {
        return Err(PreviewError::InputTooLarge);
    }
    schema::check_depth(bytes)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    encrypted: bool,
    folders: Vec<IgnoredAny>,
    items: Vec<Object<Item>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Item {
    #[serde(rename = "type")]
    kind: u8,
    name: String,
    notes: Option<String>,
    secure_note: Option<Object<NoteType>>,
    login: Option<Object<records::BitwardenLogin>>,
    identity: Option<Object<records::Identity>>,
    card: Option<Object<records::Card>>,
    #[serde(default)]
    fields: Vec<Object<IgnoredAny>>,
    #[serde(default)]
    password_history: Vec<Object<IgnoredAny>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteType {
    #[serde(rename = "type")]
    kind: u8,
}

// Closed subset of the synthetic plaintext JSON format. Opaque dictionaries
// are consumed only on records that cannot produce a session item.
fn bitwarden(bytes: &[u8]) -> Result<Plan, PreviewError> {
    preflight(bytes)?;
    let Object(export): Object<Export> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if export.encrypted
        || !export.folders.is_empty()
        || !(1..=MAX_ITEMS).contains(&export.items.len())
    {
        return Err(INVALID);
    }
    let mut result = Plan::default();
    for Object(item) in export.items {
        let mut omissions = vec![];
        if !item.fields.is_empty() {
            omissions.push(Omission::CustomFields);
        }
        if !item.password_history.is_empty() {
            omissions.push(Omission::History);
        }
        let shape = (
            item.kind,
            item.login.is_some(),
            item.secure_note.map(|Object(note)| note.kind),
            item.card.is_some(),
            item.identity.is_some(),
        );
        let kind = match shape {
            (1, true, None, false, false) => Kind::Login,
            (2, false, Some(0), false, false) => Kind::SecureNote,
            (3, false, None, true, false) => Kind::Card,
            (4, false, None, false, true) => Kind::Identity,
            _ => return Err(INVALID),
        };
        if kind != Kind::SecureNote && item.notes.is_some() {
            return Err(INVALID);
        }
        if let Some(Object(login)) = item.login {
            let candidate = login.validate(item.name, &mut omissions)?;
            result.add(kind, omissions, candidate)?;
            continue;
        }
        let candidate = match (item.card, item.identity) {
            (Some(Object(card)), None) => Some(card.validate(item.name)?),
            (None, Some(Object(identity))) => identity.validate(item.name)?,
            _ if omissions.is_empty() => item.notes.map(|notes| {
                SessionItem::SecureNote(SessionNote {
                    title: item.name,
                    notes,
                })
            }),
            _ => None,
        };
        result.add(kind, omissions, candidate)?;
    }
    Ok(result)
}

// Restrict the sample to one account and one vault with no extra metadata.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneExport {
    accounts: [Object<Account>; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Account {
    vaults: [Object<Vault>; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vault {
    items: Vec<Object<OneItem>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OneItem {
    category_uuid: String,
    overview: Option<Object<Overview>>,
    details: Object<Details>,
    state: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Overview {
    urls: Option<[Object<records::Url>; 1]>,
    title: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Details {
    notes_plain: Option<String>,
    #[serde(default, deserialize_with = "records::present")]
    sections: Option<[Object<records::Section>; 1]>,
    #[serde(default)]
    login_fields: Vec<Object<records::LoginField>>,
    #[serde(default)]
    password_history: Vec<Object<IgnoredAny>>,
    document_attributes: Option<Object<IgnoredAny>>,
}

/// Apply the ordinary inventory rules to the built-in 1Password example.
pub fn inventory() -> Result<crate::LossReport, PreviewError> {
    archive_plan(ONE)
}

fn archive_plan(bytes: &[u8]) -> Result<crate::LossReport, PreviewError> {
    plan_1pux(&archive_bytes(bytes)?)
}

pub(super) fn archive_bytes(bytes: &[u8]) -> Result<Vec<u8>, PreviewError> {
    // Build the tiny v3 archive in memory so the same ZIP and loss gates apply.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in [
        ("export.attributes", br#"{"version":3}"#.as_slice()),
        ("export.data", bytes),
    ] {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .map_err(|_| INVALID)?;
        zip.write_all(contents).map_err(|_| INVALID)?;
    }
    let archive = zip.finish().map_err(|_| INVALID)?.into_inner();
    Ok(archive)
}

fn onepassword(bytes: &[u8]) -> Result<Plan, PreviewError> {
    preflight(bytes)?;
    let mut report = archive_plan(bytes)?;
    if report.omitted != 0 || !(1..=MAX_ITEMS).contains(&report.items.len()) {
        return Err(INVALID);
    }
    report.items.sort_by_key(|row| row.ordinal);
    let mut result = Plan::default();
    let Object(export): Object<OneExport> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    let [Object(account)] = export.accounts;
    let [Object(vault)] = account.vaults;
    for Object(item) in vault.items {
        let row = report.items.get(result.rows.len()).ok_or(INVALID)?;
        if row.ordinal != result.rows.len() + 1 {
            return Err(INVALID);
        }
        let kind = match item.category_uuid.as_str() {
            "001" => Kind::Login,
            "002" => Kind::Card,
            "003" => Kind::SecureNote,
            "004" => Kind::Identity,
            _ => Kind::Other,
        };
        let Object(details) = item.details;
        let mut omissions = vec![];
        if item
            .overview
            .as_ref()
            .is_some_and(|overview| overview.0.urls.is_some())
        {
            // The general planner defers the URL. Only the closed sample
            // decoder accounts for it, and no other loss is allowed.
            if kind != Kind::Login
                || item.state != "active"
                || details.notes_plain.is_some()
                || details.sections.is_some()
                || !details.password_history.is_empty()
                || details.document_attributes.is_some()
                || row.target != Some(CandidateTarget::Login)
                || [
                    FieldCandidate::Title,
                    FieldCandidate::LoginUsername,
                    FieldCandidate::LoginPassword,
                ]
                .iter()
                .any(|&c| row.candidates.count(c) != 1)
                || row.losses.iter().count() != 1
                || row.losses.count(LossCode::UnmappedOverviewField) != 1
            {
                return Err(INVALID);
            }
            let overview = item.overview.ok_or(INVALID)?.0;
            let [Object(url)] = overview.urls.ok_or(INVALID)?;
            let candidate = url.validate(overview.title, details.login_fields)?;
            result.add(kind, omissions, Some(candidate))?;
            continue;
        }
        if kind == Kind::Login {
            if details.notes_plain.is_some() {
                return Err(INVALID);
            }
            omissions.push(Omission::Credentials);
        } else if !details.login_fields.is_empty() {
            return Err(INVALID);
        }
        if !details.password_history.is_empty() {
            omissions.push(Omission::History);
        }
        if details.document_attributes.is_some() {
            omissions.push(Omission::Files);
        }
        if kind == Kind::Login {
            if let Some([Object(section)]) = details.sections {
                if details.document_attributes.is_some() || item.state != "active" {
                    return Err(INVALID);
                }
                section.login_warnings(&row.losses, &mut omissions)?;
            }
        } else if let Some([Object(section)]) = details.sections {
            if !omissions.is_empty() || details.notes_plain.is_some() || item.state != "active" {
                return Err(INVALID);
            }
            section.check_losses(&row.losses)?;
            let candidate = section.validate(kind, item.overview.ok_or(INVALID)?.0.title)?;
            result.add(kind, omissions, Some(candidate))?;
            continue;
        }
        for (code, _) in row.losses.iter() {
            match code {
                LossCode::NonActiveItem => omissions.push(Omission::Inactive),
                LossCode::OtpDeferred | LossCode::HotpDeferred | LossCode::PasskeyDeferred
                    if kind == Kind::Login => {}
                LossCode::UnsupportedCategory
                | LossCode::PasswordHistoryDeferred
                | LossCode::DocumentMetadataDeferred => (),
                _ => return Err(INVALID),
            }
        }
        let candidate = if kind == Kind::SecureNote && omissions.is_empty() {
            if row.target != Some(CandidateTarget::SecureNote)
                || row.candidates.count(FieldCandidate::Title) != 1
                || row.candidates.count(FieldCandidate::NoteText) != 1
            {
                return Err(INVALID);
            }
            Some(SessionItem::SecureNote(SessionNote {
                title: item.overview.ok_or(INVALID)?.0.title,
                notes: details.notes_plain.ok_or(INVALID)?,
            }))
        } else {
            None
        };
        result.add(kind, omissions, candidate)?;
    }
    if result.rows.len() != report.items.len() {
        return Err(INVALID);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn altered(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
        let text = std::str::from_utf8(bytes).unwrap();
        assert!(text.contains(from));
        text.replacen(from, to, 1).into_bytes()
    }

    #[test]
    fn reject_ambiguous_or_malformed_bitwarden_shapes() {
        for (from, to) in [
            ("false", "true"),
            ("false", "false,\"encrypted\": false"),
            ("\"folders\": []", "\"folders\": [{}]"),
            ("\"secureNote\": {\"type\": 0}", "\"secureNote\": [0]"),
            (
                "\"secureNote\": {\"type\": 0}",
                "\"secureNote\": {\"type\": 9}",
            ),
            ("\"type\": 2", "\"type\": 2, \"login\": {}"),
            (
                "\"type\": 2",
                "\"type\": 2, \"collectionIds\": [\"omitted-id\"]",
            ),
            (
                "\"type\": 2",
                "\"type\": 2, \"name\": \"omitted-duplicate\"",
            ),
            ("Bitwarden sample note", " "),
            ("Bitwarden sample note", "omitted-\\n"),
            ("Bitwarden sample note", &"x".repeat(129)),
            (
                ", \"fields\": [{\"type\":1,\"name\":\"omitted-name\",\"value\":\"omitted-field\"}]",
                "",
            ),
        ] {
            let error = bitwarden(&altered(BITWARDEN, from, to)).err().unwrap();
            assert_eq!(error, INVALID);
            assert!(!format!("{error:?} {error}").contains("omitted-"));
        }
    }

    #[test]
    fn reject_extra_ambiguous_or_unrepresentable_structured_values() {
        for (from, to) in [
            ("0000000000001405", "0000000000011405"),
            ("203105", "203113"),
            ("203105", "203100"),
            ("203105", "203105,\"otp\":\"omitted-secret\""),
            ("cardholder", "ccnum"),
            ("creditCardNumber", "string"),
            ("firstname", "omitted-id"),
            ("ada-sample@example.invalid", "ada@example.com"),
            ("Ada Example", " Ada Example"),
            (
                "\"sections\":[",
                "\"notesPlain\":\"omitted-body\",\"sections\":[",
            ),
            ("\"sections\":[", "\"documentAttributes\":{},\"sections\":["),
            ("\"sections\":[", "\"passwordHistory\":[{}],\"sections\":["),
            ("\"fields\":[", "\"title\":\"omitted-title\",\"fields\":["),
            ("\"id\":\"ccnum\"", "\"id\":\"ccnum\",\"id\":\"ccnum\""),
            (
                "\"002\",\"state\":\"active\"",
                "\"002\",\"state\":\"archived\"",
            ),
        ] {
            assert_eq!(onepassword(&altered(ONE, from, to)).err(), Some(INVALID));
        }
        for (from, to) in [
            ("0000000000002607", "00000000000026x7"),
            ("0000000000002607", "2607"),
            ("2032", "2100"),
            ("\"07\"", "\"7\""),
            ("Robin Example", "Robin Example "),
            ("Robin Example", &"a".repeat(129)),
            ("robin-sample", "robin+sample"),
            ("robin-sample", &"a".repeat(33)),
            ("\"number\":", "\"code\":\"omitted-code\",\"number\":"),
            (
                "\"email\":",
                "\"email\":\"other@example.invalid\",\"email\":",
            ),
            ("\"card\":", "\"fields\":[{}],\"card\":"),
            ("\"card\":", "\"notes\":\"omitted-body\",\"card\":"),
            ("\"card\":", "\"passwordHistory\":[{}],\"card\":"),
        ] {
            assert_eq!(
                bitwarden(&altered(BITWARDEN, from, to)).err(),
                Some(INVALID)
            );
        }
    }

    #[test]
    fn login_handoff_is_closed_and_reversible() {
        for (from, to) in [
            ("gallery.example.invalid", "gallery.example.com"),
            ("gallery.example.invalid", "gallery.example.invalid/path"),
            ("gallery.example.invalid", "a.b.example.invalid"),
            ("gallery.example.invalid", "-gallery.example.invalid"),
            ("https://", "http://"),
            ("ada.sample", "ada@example.invalid"),
            ("gallery-demo-only", " "),
            ("Sample gallery login", ""),
            (
                r#""urls":["#,
                r#""urls":[{"url":"https://other.example.invalid"},"#,
            ),
            (r#""url":"https"#, r#""url":"x","url":"https"#),
            (
                r#""value":"ada.sample""#,
                r#""value":"ada.sample","extra":1"#,
            ),
            (
                r#""designation":"password","value":"gallery"#,
                r#""designation":"username","value":"gallery"#,
            ),
            (
                r#""details":{"loginFields":[{"designation":"username","value":"ada.sample""#,
                r#""details":{"passwordHistory":[{}],"loginFields":[{"designation":"username","value":"ada.sample""#,
            ),
        ] {
            assert!(onepassword(&altered(ONE, from, to)).is_err());
        }
        for (from, to) in [
            (
                "garden.example.invalid",
                "garden.example.invalid@other.example.invalid",
            ),
            ("garden.example.invalid", "Garden.example.invalid"),
            ("garden.example.invalid", "garden.example.invalid."),
            ("garden.example.invalid", "garden-.example.invalid"),
            (
                "garden.example.invalid",
                "abcdefghijklmnopqrstuvwxyz1234567.example.invalid",
            ),
            ("robin.sample", "robin+sample"),
            ("robin.sample", &"u".repeat(33)),
            ("garden-demo-only", "x\\n"),
            ("garden-demo-only", &"p".repeat(129)),
            (
                r#""uris":["#,
                r#""uris":[{"uri":"https://other.example.invalid"},"#,
            ),
            (r#""uris":"#, r#""password":"other","uris":"#),
            (r#""uris":"#, r#""totp":"other","uris":"#),
            (r#""uris":"#, r#""fido2Credentials":[],"uris":"#),
            (r#""uri":"#, r#""match":0,"uri":"#),
            (
                r#""name": "Sample garden"#,
                r#""fields":[{}],"name": "Sample garden"#,
            ),
            (
                r#""name": "Sample garden"#,
                r#""passwordHistory":[{}],"name": "Sample garden"#,
            ),
            (
                r#""name": "Sample garden"#,
                r#""notes":"extra","name": "Sample garden"#,
            ),
        ] {
            assert!(bitwarden(&altered(BITWARDEN, from, to)).is_err());
        }
    }

    #[test]
    fn warnings_follow_the_fields_without_unlocking_the_row() {
        use Omission::*;
        let one = onepassword(&altered(ONE, "otpauth://hotp/", "otpauth://totp/")).unwrap();
        assert_eq!(one.rows[1].omissions, [Credentials, History, Totp, Passkey]);
        let bw = bitwarden(&altered(BITWARDEN, "otpauth://totp/", "otpauth://hotp/")).unwrap();
        assert_eq!(bw.rows[0].omissions, [Credentials, Hotp, Passkey]);
        let one = onepassword(&altered(
            ONE,
            r#"{"id":"factor","value":{"otp":"otpauth://hotp/omitted-example"}},"#,
            "",
        ))
        .unwrap();
        assert_eq!(one.rows[1].omissions, [Credentials, History, Passkey]);
        let bw = bitwarden(&altered(
            BITWARDEN,
            r#","fido2Credentials":[{"credentialId":"omitted-marker"}]"#,
            "",
        ))
        .unwrap();
        assert_eq!(bw.rows[0].omissions, [Credentials, Totp]);
        for (plan, index) in [(one, 1), (bw, 0)] {
            assert_eq!(plan.rows[index].mapping, Mapping::Review);
            assert_eq!(plan.eligible.len(), 4);
            assert!(plan.eligible.iter().all(|(i, _)| *i != index + 1));
        }
    }

    #[test]
    fn malformed_and_ambiguous_factor_markers_fail_without_values() {
        for (from, to) in [
            ("otpauth://hotp/", "otpauth://hotp-extra/"),
            ("omitted-example", "omitted-example?counter=1"),
            (r#""otp":"#, r#""otp":"omitted-other","otp":"#),
            (r#""otp":"#, r#""passkey":{},"otp":"#),
            (r#""factor""#, r#""credential""#),
            (r#""passkey":"#, r#""passkey":null,"passkey":"#),
            (
                r#""passkey":{"credentialId":"omitted-marker"}"#,
                r#""passkey":null"#,
            ),
            (
                r#""credentialId":"#,
                r#""privateKey":"omitted-extra","credentialId":"#,
            ),
            (
                r#""fields": ["#,
                r#""fields": [{"id":"factor","value":{"otp":"otpauth://totp/omitted-example"}},"#,
            ),
        ] {
            let error = onepassword(&altered(ONE, from, to)).err().unwrap();
            assert_eq!(error, INVALID);
            assert!(!format!("{error} {error:?}").contains("omitted-"));
        }
        for (from, to) in [
            ("otpauth://totp/", "https://"),
            ("omitted-example", "omitted-example?secret=omitted-other"),
            (r#""totp":"#, r#""totp":null,"totp":"#),
            (
                r#""totp":"otpauth://totp/omitted-example""#,
                r#""totp":null"#,
            ),
            (
                r#""fido2Credentials":"#,
                r#""fido2Credentials":[],"fido2Credentials":"#,
            ),
            (r#"[{"credentialId":"omitted-marker"}]"#, "null"),
            (r#"[{"credentialId":"omitted-marker"}]"#, "[]"),
            (
                r#""credentialId":"#,
                r#""credentialId":"omitted-other","credentialId":"#,
            ),
            ("omitted-marker", ""),
            (
                r#""uris":"#,
                r#""totp":"otpauth://totp/omitted-example","uris":"#,
            ),
            (
                r#""uris":"#,
                r#""fido2Credentials":[{"credentialId":"omitted-marker"}],"uris":"#,
            ),
        ] {
            let error = bitwarden(&altered(BITWARDEN, from, to)).err().unwrap();
            assert_eq!(error, INVALID);
            assert!(!format!("{error} {error:?}").contains("omitted-"));
        }
    }

    #[test]
    fn bound_input_depth_and_item_count() {
        for decode in [onepassword, bitwarden] {
            assert_eq!(
                decode(&vec![b' '; MAX_BYTES + 1]).err(),
                Some(PreviewError::InputTooLarge)
            );
            assert_eq!(
                decode(&[b'['; 33]).err(),
                Some(PreviewError::ExportDepthExceeded)
            );
        }
        let item = r#"{"type":1,"name":"x","login":{}}"#;
        for count in [0, MAX_ITEMS, MAX_ITEMS + 1] {
            let items = vec![item; count].join(",");
            let bytes = format!(r#"{{"encrypted":false,"folders":[],"items":[{items}]}}"#);
            let result = bitwarden(bytes.as_bytes());
            assert_eq!(result.is_ok(), count == MAX_ITEMS);
            if let Ok(plan) = result {
                assert!(plan.eligible.is_empty());
            }
        }
    }

    #[test]
    fn incomplete_1pux_and_unknown_fields_never_create_a_session_note() {
        for (from, to) in [
            ("\"accounts\":", "\"extra\":0,\"accounts\":"),
            ("\"overview\":", "\"extra\":0,\"overview\":"),
            ("1Password sample note", ""),
            ("\"notesPlain\":", "\"notesPlain\":\"x\",\"notesPlain\":"),
            (
                ",\"documentAttributes\":{\"fileName\":\"omitted-document\"}",
                "",
            ),
        ] {
            assert!(onepassword(&altered(ONE, from, to)).is_err());
        }
    }
}
