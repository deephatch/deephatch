//! Secret-free projections for the synthetic field and attachment fixtures.

use std::{collections::BTreeMap, fmt};

use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::value::RawValue;

use crate::{MAX_NAME, MAX_REVIEW_ITEMS, Preview, PreviewError, schema, validate_name};

/// Source field shapes recognized by the offline fixture rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldCandidate {
    Title,
    LoginUsername,
    LoginPassword,
    NoteText,
}

/// Proposed synthetic destination kind. Does not authorize a transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CandidateTarget {
    Login,
    SecureNote,
}

impl FieldCandidate {
    /// Fixed destination field for an observed source candidate.
    pub const fn destination_path(self) -> &'static str {
        match self {
            Self::Title => "name",
            Self::LoginUsername => "login.username",
            Self::LoginPassword => "login.password",
            Self::NoteText => "notes",
        }
    }

    pub const ALL: [Self; 4] = [
        Self::Title,
        Self::LoginUsername,
        Self::LoginPassword,
        Self::NoteText,
    ];
}

/// Fixed reasons to review the source before a future import.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LossCode {
    NonActiveItem,
    UnsupportedCategory,
    UnmappedItemField,
    UnmappedOverviewField,
    UnmappedDetailField,
    UnmappedLoginField,
    UnmappedSectionField,
    PasswordHistoryDeferred,
    SshKeyDeferred,
    SshKeyMaterialMissing,
    PasskeyDeferred,
    DocumentMetadataDeferred,
    AttachmentReferenceUnresolved,
    AttachmentEntryMissing,
    AttachmentTransferDeferred,
    NoCandidateFields,
    SectionMetadataDeferred,
    ConcealedFieldDeferred,
    OtpDeferred,
    RecoveryCodesDeferred,
    HotpDeferred,
}

impl LossCode {
    pub const ALL: [Self; 21] = [
        Self::NonActiveItem,
        Self::UnsupportedCategory,
        Self::UnmappedItemField,
        Self::UnmappedOverviewField,
        Self::UnmappedDetailField,
        Self::UnmappedLoginField,
        Self::UnmappedSectionField,
        Self::PasswordHistoryDeferred,
        Self::SshKeyDeferred,
        Self::SshKeyMaterialMissing,
        Self::PasskeyDeferred,
        Self::DocumentMetadataDeferred,
        Self::AttachmentReferenceUnresolved,
        Self::AttachmentEntryMissing,
        Self::AttachmentTransferDeferred,
        Self::NoCandidateFields,
        Self::SectionMetadataDeferred,
        Self::ConcealedFieldDeferred,
        Self::OtpDeferred,
        Self::RecoveryCodesDeferred,
        Self::HotpDeferred,
    ];

    pub fn action(self) -> &'static str {
        match self {
            Self::SectionMetadataDeferred => {
                "Check the source section labels and grouping before moving these fields."
            }
            Self::ConcealedFieldDeferred => {
                "Keep the original hidden value. Do not copy it to a visible text field."
            }
            Self::NoCandidateFields => {
                "Check the source item. No field was recognized for transfer."
            }
            Self::NonActiveItem => {
                "Review whether the archived or trashed source item should be restored."
            }
            Self::UnsupportedCategory => {
                "Keep the source item until its template has a verified mapping."
            }
            Self::UnmappedItemField => "Review the extra item properties in the source.",
            Self::UnmappedOverviewField => {
                "Review the source overview for extra, repeated, or malformed fields."
            }
            Self::UnmappedDetailField => {
                "Review the source details for extra, repeated, or malformed fields."
            }
            Self::UnmappedLoginField => {
                "Review login fields for extra, repeated, or malformed entries."
            }
            Self::UnmappedSectionField => {
                "Review the source section fields for values that need a mapping."
            }
            Self::PasswordHistoryDeferred => {
                "Keep the source password history until its transfer is verified."
            }
            Self::SshKeyDeferred => {
                "Keep the source SSH key until its transfer and usability are verified."
            }
            Self::SshKeyMaterialMissing => {
                "Check the source SSH key record for private key material."
            }
            Self::PasskeyDeferred => crate::coverage::PASSKEY_ACTION,
            Self::OtpDeferred => crate::coverage::OTP_ACTION,
            Self::HotpDeferred => crate::coverage::HOTP_ACTION,
            Self::RecoveryCodesDeferred => crate::coverage::RECOVERY_ACTION,
            Self::DocumentMetadataDeferred => {
                "Review the document metadata and retain the original document."
            }
            Self::AttachmentReferenceUnresolved => {
                "Check that the source attachment has one valid archive path."
            }
            Self::AttachmentEntryMissing => {
                "Check that the export includes the referenced attachment file."
            }
            Self::AttachmentTransferDeferred => {
                "Keep the original attachment until its contents and transfer are verified."
            }
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct CandidateCounts([usize; FieldCandidate::ALL.len()]);

impl CandidateCounts {
    pub fn count(&self, field: FieldCandidate) -> usize {
        self.0[field as usize]
    }

    pub fn iter(&self) -> impl Iterator<Item = (FieldCandidate, usize)> + '_ {
        FieldCandidate::ALL
            .into_iter()
            .map(|field| (field, self.count(field)))
            .filter(|(_, count)| *count != 0)
    }
}

impl fmt::Debug for CandidateCounts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct LossCounts([usize; LossCode::ALL.len()]);

impl LossCounts {
    pub fn count(&self, code: LossCode) -> usize {
        self.0[code as usize]
    }

    pub fn iter(&self) -> impl Iterator<Item = (LossCode, usize)> + '_ {
        LossCode::ALL
            .into_iter()
            .map(|code| (code, self.count(code)))
            .filter(|(_, count)| *count != 0)
    }

    fn add(&mut self, code: LossCode, count: usize) {
        self.0[code as usize] += count;
    }
}

impl fmt::Debug for LossCounts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LossReport {
    pub preview: Preview,
    pub candidates: CandidateCounts,
    pub losses: LossCounts,
    /// Distinct source items with findings, including omitted rows.
    pub items_needing_review: usize,
    /// Up to 128 rows in source order, with findings taking precedence.
    pub items: Vec<LossItem>,
    /// Further rows counted in the totals.
    pub omitted: usize,
    /// Validated ZIP entries without a matching path reference in the projection.
    pub unreferenced_file_entries: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LossItem {
    /// One-based position across the accounts and vaults in this input.
    pub ordinal: usize,
    pub category: crate::coverage::Category,
    /// Present only when at least one field has a provisional destination.
    pub target: Option<CandidateTarget>,
    pub candidates: CandidateCounts,
    pub losses: LossCounts,
}

impl LossReport {
    pub fn passkey_evidence(&self) -> crate::coverage::PasskeyEvidence {
        use crate::coverage::PasskeyEvidence::*;
        if self.losses.count(LossCode::PasskeyDeferred) > 0 {
            MarkerOnly
        } else {
            NotEstablished
        }
    }
}

pub(super) fn plan<'a>(
    bytes: &[u8],
    preview: Preview,
    file_names: impl Iterator<Item = &'a str>,
) -> Result<LossReport, PreviewError> {
    // The inventory has already validated JSON shape and depth. Borrow the
    // selected subtrees and project them without constructing a value tree.
    let data = schema::parse_data::<&RawValue>(bytes)?;
    let mut files: BTreeMap<_, _> = file_names
        .filter(|name| name.starts_with("files/") && *name != "files/")
        .map(|name| (name, false))
        .collect();
    let mut report = LossReport {
        preview,
        ..LossReport::default()
    };
    let mut candidates_only = Vec::new();
    for (position, raw_item) in data.into_items().enumerate() {
        let item = plan_item(position + 1, raw_item, &mut files)?;
        let has_findings = item.losses != LossCounts::default();
        report.items_needing_review += usize::from(has_findings);
        for (field, count) in item.candidates.iter() {
            report.candidates.0[field as usize] += count;
        }
        for (code, count) in item.losses.iter() {
            report.losses.add(code, count);
        }
        let rows = if has_findings {
            &mut report.items
        } else {
            &mut candidates_only
        };
        if rows.len() < MAX_REVIEW_ITEMS {
            rows.push(item);
        } else {
            report.omitted += 1;
        }
    }
    let available = MAX_REVIEW_ITEMS - report.items.len();
    report.omitted += candidates_only.len().saturating_sub(available);
    report
        .items
        .extend(candidates_only.into_iter().take(available));
    report.items.sort_unstable_by_key(|item| item.ordinal);
    report.unreferenced_file_entries = files.values().filter(|&&referenced| !referenced).count();
    Ok(report)
}

fn plan_item(
    ordinal: usize,
    raw_item: &RawValue,
    files: &mut BTreeMap<&str, bool>,
) -> Result<LossItem, PreviewError> {
    use LossCode as L;
    let item: Fields<'_> =
        serde_json::from_str(raw_item.get()).map_err(|_| PreviewError::InvalidExportData)?;
    let active = item.text("state").as_deref() == Some("active")
        && item.one("trashed").is_none_or(|raw| raw.get() == "false");
    use crate::coverage::Category;
    let category = Category::from_source_id(&item.text("categoryUuid").unwrap_or_default());
    let login = category == Category::Login;
    let recognized_category = login || category == Category::SecureNote;
    let mut result = LossItem {
        ordinal,
        category,
        ..LossItem::default()
    };
    result.losses.add(L::NonActiveItem, usize::from(!active));
    result
        .losses
        .add(L::UnsupportedCategory, usize::from(!recognized_category));
    result.losses.add(
        L::UnmappedItemField,
        item.other_count(&[
            "categoryUuid",
            "state",
            "trashed",
            "overview",
            "details",
            "file",
            "attachments",
        ]),
    );
    let eligible = active && recognized_category;
    let overview = item.get("overview");
    if let [raw] = overview {
        if let Some(overview) = Fields::parse(raw) {
            result.text_candidate(
                &overview,
                "title",
                eligible,
                FieldCandidate::Title,
                L::UnmappedOverviewField,
            );
            result
                .losses
                .add(L::UnmappedOverviewField, overview.other_count(&["title"]));
        } else if raw.get() != "null" {
            result.losses.add(L::UnmappedOverviewField, 1);
        }
    } else {
        result.losses.add(L::UnmappedOverviewField, overview.len());
    }
    if let Some(file) = item.one("file").filter(|raw| raw.get() != "null") {
        result.attachment(file, files);
    }
    result.attachments(&item, files);
    if let Some(details) = item.one("details").and_then(Fields::parse) {
        result.details(&details, eligible, login, files);
    }
    if category == Category::SshKey
        && result.losses.count(L::SshKeyDeferred) == 0
        && result.losses.count(L::SshKeyMaterialMissing) == 0
    {
        result.losses.add(L::SshKeyMaterialMissing, 1);
    }
    if eligible {
        if result.candidates == CandidateCounts::default() {
            result.losses.add(L::NoCandidateFields, 1);
        } else {
            result.target = Some(if login {
                CandidateTarget::Login
            } else {
                CandidateTarget::SecureNote
            });
        }
    }
    Ok(result)
}

impl LossItem {
    fn text_candidate(
        &mut self,
        fields: &Fields<'_>,
        name: &str,
        eligible: bool,
        candidate: FieldCandidate,
        unmapped: LossCode,
    ) {
        let values = fields.get(name);
        if let [raw] = values
            && eligible
            && valid_text(raw)
        {
            self.candidates.0[candidate as usize] += 1;
        } else {
            self.losses.add(unmapped, values.len());
        }
    }

    fn details(
        &mut self,
        details: &Fields<'_>,
        eligible: bool,
        login: bool,
        files: &mut BTreeMap<&str, bool>,
    ) {
        use LossCode as L;
        self.text_candidate(
            details,
            "notesPlain",
            eligible,
            FieldCandidate::NoteText,
            L::UnmappedDetailField,
        );
        self.losses.add(
            L::UnmappedDetailField,
            details.other_count(&[
                "notesPlain",
                "loginFields",
                "passwordHistory",
                "sections",
                "documentAttributes",
                "attachments",
            ]),
        );
        self.login_fields(details.get("loginFields"), eligible && login);
        self.losses.add(
            L::PasswordHistoryDeferred,
            details.array("passwordHistory").len(),
        );
        for section in details.array("sections") {
            if let Some(section) = Fields::parse(section) {
                self.losses.add(
                    L::UnmappedSectionField,
                    section.other_count(&["name", "title", "fields"]),
                );
                self.losses.add(
                    L::SectionMetadataDeferred,
                    usize::from(
                        !section.get("name").is_empty() || !section.get("title").is_empty(),
                    ),
                );
                for field in section.array("fields") {
                    self.section_field(field);
                }
            }
        }
        if details
            .one("documentAttributes")
            .is_some_and(|raw| raw.get() != "null")
        {
            self.losses.add(L::DocumentMetadataDeferred, 1);
        }
        self.attachments(details, files);
    }

    fn login_fields(&mut self, lists: &[&RawValue], eligible: bool) {
        use FieldCandidate as F;
        use LossCode::UnmappedLoginField;
        let unique_list = lists.len() == 1;
        let mut designations = [(0, 0); 2];
        let mut ambiguous = [false; 2];
        for raw in lists {
            if raw.get() == "null" {
                continue;
            }
            let Ok(fields) = serde_json::from_str::<Vec<&RawValue>>(raw.get()) else {
                self.losses.add(UnmappedLoginField, 1);
                continue;
            };
            for raw in fields {
                let Some(fields) = Fields::parse(raw) else {
                    self.losses.add(UnmappedLoginField, 1);
                    continue;
                };
                let keys = fields.get("designation");
                let [designation] = keys else {
                    // A malformed record can still name a candidate that
                    // appears in a sibling. Count the record once and block
                    // every slot named by its keys.
                    for index in keys.iter().filter_map(|raw| login_designation(raw)) {
                        ambiguous[index] = true;
                    }
                    self.losses.add(UnmappedLoginField, 1);
                    continue;
                };
                let Some(index) = login_designation(designation) else {
                    self.losses.add(UnmappedLoginField, 1);
                    continue;
                };
                let (total, text) = &mut designations[index];
                *total += 1;
                if login_candidate(&fields, index) {
                    *text += 1;
                }
            }
        }
        for (index, (field, (total, text))) in [F::LoginUsername, F::LoginPassword]
            .into_iter()
            .zip(designations)
            .enumerate()
        {
            if eligible && unique_list && !ambiguous[index] && total == 1 && text == 1 {
                self.candidates.0[field as usize] += 1;
            } else {
                self.losses.add(UnmappedLoginField, total);
            }
        }
    }

    fn section_field(&mut self, raw: &RawValue) {
        use LossCode as L;
        let Some(field) = Fields::parse(raw) else {
            self.losses.add(L::UnmappedSectionField, 1);
            return;
        };
        let values = field.get("value");
        // Detect advisory markers even in mixed or repeated values. Count each
        // reason once per field and keep the general ambiguity warning.
        let mut markers = LossCounts::default();
        let mut unmapped = true;
        for raw in values {
            let Some(value) = Fields::parse(raw) else {
                continue;
            };
            for (key, code) in [
                ("concealed", L::ConcealedFieldDeferred),
                ("passkey", L::PasskeyDeferred),
                ("recoveryCodes", L::RecoveryCodesDeferred),
            ] {
                markers.add(code, value.get(key).len());
            }
            for otp in value.get("totp").iter().chain(value.get("otp")) {
                markers.add(L::OtpDeferred, 1);
                if text_matches(otp, hotp_marker) == Some(true) {
                    markers.add(L::HotpDeferred, 1);
                }
            }
            for key in value.get("sshKey") {
                let code = if empty_key_marker(key) {
                    L::SshKeyMaterialMissing
                } else {
                    L::SshKeyDeferred
                };
                markers.add(code, 1);
            }
            if values.len() == 1
                && matches!(
                    value.only_field(),
                    Some(("sshKey" | "passkey" | "totp" | "otp" | "recoveryCodes", _))
                )
            {
                unmapped = false;
            }
        }
        for (code, _) in markers.iter() {
            self.losses.add(code, 1);
        }
        self.losses
            .add(L::UnmappedSectionField, usize::from(unmapped));
    }

    fn attachments(&mut self, fields: &Fields<'_>, files: &mut BTreeMap<&str, bool>) {
        for raw in fields.array("attachments") {
            self.attachment(raw, files);
        }
    }

    fn attachment(&mut self, raw: &RawValue, files: &mut BTreeMap<&str, bool>) {
        use LossCode as L;
        let path = Fields::parse(raw)
            .and_then(|reference| reference.text("path"))
            .filter(|path| {
                path.len() <= MAX_NAME
                    && path.starts_with("files/")
                    && path != "files/"
                    && validate_name(path).is_ok()
            });
        let issue = match path {
            None => L::AttachmentReferenceUnresolved,
            Some(path) => match files.get_mut(path.as_str()) {
                None => L::AttachmentEntryMissing,
                Some(referenced) => {
                    *referenced = true;
                    L::AttachmentTransferDeferred
                }
            },
        };
        self.losses.add(issue, 1);
    }
}

// A nonempty marker still does not prove that a usable private key exists.
fn empty_key_marker(raw: &RawValue) -> bool {
    raw.get() == "null"
        || Fields::parse(raw).is_some_and(|object| object.0.is_empty())
        || blank_text(raw) == Some(true)
}

fn login_candidate(fields: &Fields<'_>, index: usize) -> bool {
    if !fields.one("value").is_some_and(valid_text)
        || fields.other_count(&["designation", "value", "id", "name", "type", "fieldType"]) != 0
        || ["id", "name"]
            .iter()
            .any(|name| !fields.get(name).is_empty() && !fields.one(name).is_some_and(valid_text))
    {
        return false;
    }
    // The format description and example use different spellings. Never
    // silently pick a winner or infer a designation from a form type.
    let raw = match (fields.get("type"), fields.get("fieldType")) {
        ([], []) => return true,
        ([raw], []) | ([], [raw]) => raw,
        _ => return false,
    };
    matches!(
        (
            index,
            serde_json::from_str::<String>(raw.get()).ok().as_deref()
        ),
        (0, Some("T" | "E")) | (1, Some("P"))
    )
}

fn login_designation(raw: &RawValue) -> Option<usize> {
    match serde_json::from_str::<String>(raw.get()).ok()?.as_str() {
        "username" => Some(0),
        "password" => Some(1),
        _ => None,
    }
}

fn valid_text(raw: &RawValue) -> bool {
    blank_text(raw).is_some()
}

// An explicit type warrants review even when the remaining URI is unusable.
// Never parse its label, seed or counter, or search inside unrelated values.
fn hotp_marker(value: &str) -> bool {
    const PREFIX: &str = "otpauth://hotp";
    let text = value.trim();
    text.get(..PREFIX.len())
        .is_some_and(|s| s.eq_ignore_ascii_case(PREFIX))
        && matches!(
            text.as_bytes().get(PREFIX.len()),
            None | Some(b'/' | b'?' | b'#')
        )
}

fn blank_text(raw: &RawValue) -> Option<bool> {
    text_matches(raw, |value| value.trim().is_empty())
}

// Only the predicate result survives the JSON visitor.
fn text_matches(raw: &RawValue, predicate: fn(&str) -> bool) -> Option<bool> {
    struct DiscardText(fn(&str) -> bool);

    impl Visitor<'_> for DiscardText {
        type Value = bool;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a text value")
        }

        fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<bool, E> {
            Ok((self.0)(value))
        }
    }

    serde_json::Deserializer::from_str(raw.get())
        .deserialize_str(DiscardText(predicate))
        .ok()
}

/// A shallow view of one object. Values borrow the bounded JSON and property
/// names are only used internally. Repeated keys remain visible to the rules.
struct Fields<'a>(BTreeMap<String, Vec<&'a RawValue>>);

impl<'de> Deserialize<'de> for Fields<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FieldVisitor;

        impl<'de> Visitor<'de> for FieldVisitor {
            type Value = Fields<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a field object")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut fields = BTreeMap::<String, Vec<&RawValue>>::new();
                while let Some((key, value)) = map.next_entry()? {
                    fields.entry(key).or_default().push(value);
                }
                Ok(Fields(fields))
            }
        }
        deserializer.deserialize_map(FieldVisitor)
    }
}

impl<'a> Fields<'a> {
    fn parse(raw: &'a RawValue) -> Option<Self> {
        serde_json::from_str(raw.get()).ok()
    }

    fn get(&self, name: &str) -> &[&'a RawValue] {
        self.0.get(name).map_or(&[], Vec::as_slice)
    }

    fn one(&self, name: &str) -> Option<&'a RawValue> {
        match self.get(name) {
            [raw] => Some(raw),
            _ => None,
        }
    }

    fn only_field(&self) -> Option<(&str, &'a RawValue)> {
        if self.0.len() != 1 {
            return None;
        }
        self.0
            .keys()
            .next()
            .and_then(|name| self.one(name).map(|raw| (name.as_str(), raw)))
    }

    fn text(&self, name: &str) -> Option<String> {
        serde_json::from_str(self.one(name)?.get()).ok()
    }

    fn array(&self, name: &str) -> Vec<&'a RawValue> {
        self.one(name)
            .and_then(|raw| serde_json::from_str(raw.get()).ok())
            .unwrap_or_default()
    }

    fn other_count(&self, known: &[&str]) -> usize {
        self.0
            .iter()
            .filter(|(name, _)| !known.contains(&name.as_str()))
            .map(|(_, values)| values.len())
            .sum()
    }
}
