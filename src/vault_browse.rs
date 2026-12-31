//! Native read-only browsing and title search in an unlocked vault.

use std::sync::Arc;

use crate::{SessionPermit, vault_service::VaultService};

pub const MAX_ITEM_ID_BYTES: usize = 128;
pub const MAX_TITLE_QUERY_BYTES: usize = 256;
pub const TITLE_SEARCH_PAGE_SIZE: usize = 100;

/// Accepts opaque IDs of 1–128 UTF-8 bytes without whitespace or control characters.
pub fn is_valid_item_id(item_id: &str) -> bool {
    (1..=MAX_ITEM_ID_BYTES).contains(&item_id.len())
        && !item_id
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedItemKind {
    Login,
    Card,
    Identity,
    SshKey,
    Other,
}

/// Fixed offline forms. A caller can only obtain a schema by exact lookup.
/// Labels are also the canonical native keys, never supplied by the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SampleSchema(&'static str, &'static [&'static str]);

impl SampleSchema {
    pub fn from_wire(name: &str) -> Option<Self> {
        const SCHEMAS: &[SampleSchema] = &[
            SampleSchema("sample_document", &["Format", "Description"]),
            SampleSchema("sample_api_credential", &["Service", "Scope", "Token"]),
            SampleSchema(
                "sample_bank_account",
                &["Institution", "Account number", "Routing number"],
            ),
            SampleSchema("sample_crypto_wallet", &["Wallet", "Network"]),
            SampleSchema("sample_database", &["Host", "Username", "Password"]),
            SampleSchema(
                "sample_driver_license",
                &["Holder", "Region", "License number"],
            ),
            SampleSchema(
                "sample_email_account",
                &["Address", "Incoming server", "Outgoing server"],
            ),
            SampleSchema("sample_medical_record", &["Provider", "Record type"]),
            SampleSchema("sample_membership", &["Organization", "Level", "Member ID"]),
            SampleSchema(
                "sample_outdoor_license",
                &["Permit type", "Region", "Permit number"],
            ),
            SampleSchema(
                "sample_passport",
                &["Holder", "Issuing country", "Passport number"],
            ),
            SampleSchema("sample_reward_program", &["Program", "Tier", "Member ID"]),
            SampleSchema("sample_ssh_key", &["Purpose", "Host"]),
            SampleSchema("sample_server", &["Host", "Username", "Password"]),
            SampleSchema(
                "sample_social_security_number",
                &["Name", "Issuing agency", "Identifier"],
            ),
            SampleSchema(
                "sample_software_license",
                &["Product", "Edition", "License key"],
            ),
            SampleSchema(
                "sample_wireless_router",
                &["Network", "Network password", "Admin password"],
            ),
        ];
        SCHEMAS.iter().copied().find(|schema| schema.wire() == name)
    }

    pub fn wire(self) -> &'static str {
        self.0
    }

    pub fn labels(self) -> &'static [&'static str] {
        self.1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Structured(SampleSchema),
    /// Read-only, projected by the synthetic sync client.
    SyncedLogin,
    /// Offline demonstration only.
    SampleLogin,
    /// Standalone password in the offline sample only.
    SamplePassword,
    Card,
    Identity,
}
impl RecordKind {
    pub fn label(self, key: &str) -> Option<&'static str> {
        match (self, key) {
            (Self::Structured(schema), key) => {
                schema.labels().iter().copied().find(|label| *label == key)
            }
            (Self::SyncedLogin | Self::SampleLogin, "website") => Some("Website"),
            (Self::SyncedLogin | Self::SampleLogin, "username") => Some("Username"),
            (Self::SyncedLogin | Self::SampleLogin | Self::SamplePassword, "password") => {
                Some("Password")
            }
            (Self::Card, "cardholderName") => Some("Cardholder"),
            (Self::Card, "brand") => Some("Brand"),
            (Self::Card, "number") => Some("Number"),
            (Self::Card, "expMonth") => Some("Expiration month"),
            (Self::Card, "expYear") => Some("Expiration year"),
            (Self::Card, "code") => Some("Security code"),
            (Self::Identity, "firstName") => Some("First name"),
            (Self::Identity, "lastName") => Some("Last name"),
            (Self::Identity, "email") => Some("Email"),
            (Self::Identity, "phone") => Some("Phone"),
            (Self::Identity, "company") => Some("Company"),
            (Self::Identity, "address1") => Some("Address"),
            (Self::Identity, "city") => Some("City"),
            (Self::Identity, "state") => Some("State"),
            (Self::Identity, "postalCode") => Some("Postal code"),
            (Self::Identity, "country") => Some("Country"),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseItemKind {
    Record(RecordKind),
    SecureNote,
    Unsupported(UnsupportedItemKind),
}

/// Owned input supplied by a trusted native adapter. Unsupported types retain
/// only their identity, title and kind.
#[derive(Clone)]
pub enum BrowseItem {
    Record {
        id: String,
        title: String,
        kind: RecordKind,
        fields: Vec<(String, String)>,
    },
    SecureNote {
        id: String,
        title: String,
        notes: String,
    },
    Unsupported {
        id: String,
        title: String,
        kind: UnsupportedItemKind,
    },
}

impl BrowseItem {
    fn title(&self) -> &str {
        match self {
            Self::Record { title, .. }
            | Self::SecureNote { title, .. }
            | Self::Unsupported { title, .. } => title,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Record { id, .. }
            | Self::SecureNote { id, .. }
            | Self::Unsupported { id, .. } => id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseInputError {
    InvalidItemId,
    DuplicateItemId,
    InvalidFields,
}

/// An immutable snapshot for the search-index slot in `VaultService`.
pub struct BrowseCollection {
    items: Vec<BrowseItem>,
    lowercase_titles: Vec<String>,
    identity: Arc<()>,
}

impl BrowseCollection {
    /// Invalid or repeated IDs reject the entire collection. IDs are compared
    /// exactly. Titles and Secure Note text are preserved verbatim.
    pub fn try_new(mut items: Vec<BrowseItem>) -> Result<Self, BrowseInputError> {
        if items.iter().any(|item| !is_valid_item_id(item.id())) {
            return Err(BrowseInputError::InvalidItemId);
        }

        for item in &items {
            if let BrowseItem::Record { kind, fields, .. } = item {
                if *kind == RecordKind::SyncedLogin
                    && (!fields
                        .iter()
                        .map(|(k, _)| k.as_str())
                        .eq(["website", "username", "password"])
                        || fields
                            .iter()
                            .any(|(_, v)| v.contains(['\u{2028}', '\u{2029}'])))
                {
                    return Err(BrowseInputError::InvalidFields);
                }
                if let RecordKind::Structured(schema) = kind {
                    let ordered = fields.iter().map(|(key, _)| key.as_str());
                    if !ordered.eq(schema.labels().iter().copied())
                        || fields.iter().any(|(_, value)| value.len() > 128)
                    {
                        return Err(BrowseInputError::InvalidFields);
                    }
                }
                if *kind == RecordKind::SamplePassword
                    && (fields.len() != 1 || fields[0].1.len() > 128)
                {
                    return Err(BrowseInputError::InvalidFields);
                }
                let mut seen = std::collections::BTreeSet::new();
                for (key, value) in fields {
                    if kind.label(key).is_none()
                        || !seen.insert(key)
                        || value.trim().is_empty()
                        || value.len() > 512
                        || value.chars().any(char::is_control)
                    {
                        return Err(BrowseInputError::InvalidFields);
                    }
                }
            }
        }
        items.sort_unstable_by(|left, right| left.id().cmp(right.id()));
        if items.windows(2).any(|pair| pair[0].id() == pair[1].id()) {
            return Err(BrowseInputError::DuplicateItemId);
        }

        let lowercase_titles = items.iter().map(|item| lowercase(item.title())).collect();
        Ok(Self {
            items,
            lowercase_titles,
            identity: Arc::new(()),
        })
    }

    /// Possible duplicate across all kinds, including hidden search results.
    /// Compare whole titles after whitespace trimming, ignoring ASCII case only.
    pub fn has_matching_title(&self, title: &str) -> bool {
        let title = title.trim();
        self.items
            .iter()
            .any(|item| item.title().trim().eq_ignore_ascii_case(title))
    }

    /// Build a separate, bounded in-memory snapshot. Existing selections do
    /// not authorize detail access in the replacement collection.
    pub fn with_added_note(
        &self,
        id: String,
        title: String,
        notes: String,
        max_items: usize,
    ) -> Option<Self> {
        self.with_added_item(BrowseItem::SecureNote { id, title, notes }, max_items)
    }

    /// Validate a fresh snapshot and invalidate all existing selection handles.
    pub fn with_added_item(&self, item: BrowseItem, max_items: usize) -> Option<Self> {
        self.with_added_items(vec![item], max_items)
    }

    /// Validate a nonempty batch as one replacement snapshot. A duplicate ID,
    /// invalid record or capacity failure rejects the entire replacement.
    pub fn with_added_items(&self, additions: Vec<BrowseItem>, max_items: usize) -> Option<Self> {
        if additions.is_empty() || self.items.len().checked_add(additions.len())? > max_items {
            return None;
        }
        let mut items = self.items.clone();
        items.extend(additions);
        Self::try_new(items).ok()
    }

    /// Rebuild only from this snapshot's selection. The caller authorizes
    /// changes. Replacements must preserve both identity and kind.
    pub fn with_selection_change(
        &self,
        selection: &BrowseSelection,
        id: &str,
        replacement: Option<BrowseItem>,
    ) -> Option<Self> {
        if !Arc::ptr_eq(&self.identity, &selection.collection_identity) {
            return None;
        }
        let current = self.items.get(selection.position)?;
        if current.id() != id
            || matches!(
                current,
                BrowseItem::Unsupported { .. }
                    | BrowseItem::Record {
                        kind: RecordKind::SyncedLogin,
                        ..
                    }
            )
        {
            return None;
        }
        let mut items = self.items.clone();
        if let Some(item) = replacement {
            match (current, &item) {
                (BrowseItem::SecureNote { .. }, BrowseItem::SecureNote { .. }) => {}
                (BrowseItem::Record { kind: a, .. }, BrowseItem::Record { kind: b, .. })
                    if a == b => {}
                _ => return None,
            }
            if item.id() != id {
                return None;
            }
            items[selection.position] = item;
        } else {
            items.remove(selection.position);
        }
        Self::try_new(items).ok()
    }

    fn summary(&self, position: usize) -> BrowseSummary<'_> {
        let item = &self.items[position];
        let kind = match item {
            BrowseItem::Record { kind, .. } => BrowseItemKind::Record(*kind),
            BrowseItem::SecureNote { .. } => BrowseItemKind::SecureNote,
            BrowseItem::Unsupported { kind, .. } => BrowseItemKind::Unsupported(*kind),
        };
        BrowseSummary {
            id: item.id(),
            title: item.title(),
            kind,
            selection: BrowseSelection {
                collection_identity: Arc::clone(&self.identity),
                position,
            },
        }
    }
}

/// Opaque handle bound to the installed collection. It holds no item contents
/// and must be used with a current session permit.
#[derive(Clone)]
pub struct BrowseSelection {
    collection_identity: Arc<()>,
    position: usize,
}

pub struct BrowseSummary<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub kind: BrowseItemKind,
    pub selection: BrowseSelection,
}

pub enum BrowseDetail<'a> {
    Record {
        id: &'a str,
        title: &'a str,
        kind: RecordKind,
        fields: &'a [(String, String)],
    },
    SecureNote {
        id: &'a str,
        title: &'a str,
        notes: &'a str,
    },
    Unsupported {
        id: &'a str,
        title: &'a str,
        kind: UnsupportedItemKind,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseError {
    StaleSession,
    CollectionUnavailable,
    StaleSelection,
}

/// A native request bound to the collection and unlock that issued it. The
/// request contains no query, results, or reference to item contents.
pub struct TitleSearchRequest {
    permit: SessionPermit,
    collection_identity: Arc<()>,
}

pub struct TitleSearchResults<'a> {
    pub matches: &'a [BrowseSummary<'a>],
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleSearchError {
    StaleSession,
    CollectionUnavailable,
    StaleCollection,
    QueryTooLong,
}

fn lowercase(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

impl<S, ClipboardToken> VaultService<S, BrowseCollection, ClipboardToken> {
    /// Publish summaries in ascending ID order on the serialized native owner.
    /// The callback must deliver synchronously and keep results native.
    pub fn publish_browse_summaries(
        &self,
        permit: &SessionPermit,
        publish: impl FnOnce(&[BrowseSummary<'_>]),
    ) -> Result<(), BrowseError> {
        self.with_session(permit, |_, collection| {
            let collection = collection.ok_or(BrowseError::CollectionUnavailable)?;
            let summaries: Vec<_> = (0..collection.items.len())
                .map(|position| collection.summary(position))
                .collect();
            publish(&summaries);
            Ok(())
        })
        .ok_or(BrowseError::StaleSession)?
    }

    /// Bind a request before deferring it. A replacement collection or a new
    /// unlock requires a new request.
    pub fn begin_title_search(
        &self,
        permit: &SessionPermit,
    ) -> Result<TitleSearchRequest, TitleSearchError> {
        self.with_session(permit, |_, collection| {
            let collection = collection.ok_or(TitleSearchError::CollectionUnavailable)?;
            Ok(TitleSearchRequest {
                permit: permit.clone(),
                collection_identity: Arc::clone(&collection.identity),
            })
        })
        .ok_or(TitleSearchError::StaleSession)?
    }

    /// Match a trimmed, lowercase title substring and publish a borrowed
    /// page in ascending ID order. Offset counts preceding matching rows.
    /// Run and deliver the search synchronously on the serialized native owner.
    pub fn publish_title_search(
        &self,
        request: &TitleSearchRequest,
        query: &str,
        offset: usize,
        publish: impl FnOnce(TitleSearchResults<'_>),
    ) -> Result<(), TitleSearchError> {
        self.with_session(&request.permit, |_, collection| {
            let collection = collection.ok_or(TitleSearchError::CollectionUnavailable)?;
            if !Arc::ptr_eq(&collection.identity, &request.collection_identity) {
                return Err(TitleSearchError::StaleCollection);
            }
            if query.len() > MAX_TITLE_QUERY_BYTES {
                return Err(TitleSearchError::QueryTooLong);
            }

            let query = query.trim();
            if query.is_empty() {
                publish(TitleSearchResults {
                    matches: &[],
                    has_more: false,
                });
                return Ok(());
            }

            let query = lowercase(query);
            let mut positions = collection
                .lowercase_titles
                .iter()
                .enumerate()
                .filter(|(_, title)| title.contains(query.as_str()))
                .skip(offset);
            let matches: Vec<_> = positions
                .by_ref()
                .take(TITLE_SEARCH_PAGE_SIZE)
                .map(|(position, _)| collection.summary(position))
                .collect();
            publish(TitleSearchResults {
                matches: &matches,
                has_more: positions.next().is_some(),
            });
            Ok(())
        })
        .ok_or(TitleSearchError::StaleSession)?
    }

    /// Borrow details for a selection from this session's installed collection.
    /// The native callback must deliver synchronously on the serialized owner.
    pub fn publish_browse_detail(
        &self,
        permit: &SessionPermit,
        selection: &BrowseSelection,
        publish: impl FnOnce(BrowseDetail<'_>),
    ) -> Result<(), BrowseError> {
        self.with_session(permit, |_, collection| {
            let collection = collection.ok_or(BrowseError::CollectionUnavailable)?;
            if !Arc::ptr_eq(&collection.identity, &selection.collection_identity) {
                return Err(BrowseError::StaleSelection);
            }

            // Only a summary from this immutable collection can supply a position.
            let detail = match &collection.items[selection.position] {
                BrowseItem::SecureNote { id, title, notes } => {
                    BrowseDetail::SecureNote { id, title, notes }
                }
                BrowseItem::Record {
                    id,
                    title,
                    kind,
                    fields,
                } => BrowseDetail::Record {
                    id,
                    title,
                    kind: *kind,
                    fields,
                },
                BrowseItem::Unsupported { id, title, kind } => BrowseDetail::Unsupported {
                    id,
                    title,
                    kind: *kind,
                },
            };
            publish(detail);
            Ok(())
        })
        .ok_or(BrowseError::StaleSession)?
    }
}
