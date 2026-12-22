//! Native read-only browsing of one validated collection in an unlocked vault.

use std::sync::Arc;

use crate::{SessionPermit, vault_service::VaultService};

pub const MAX_ITEM_ID_BYTES: usize = 128;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseItemKind {
    SecureNote,
    Unsupported(UnsupportedItemKind),
}

/// Owned input supplied by a trusted native adapter. Unsupported types retain
/// only their identity, title and kind.
pub enum BrowseItem {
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
    fn id(&self) -> &str {
        match self {
            Self::SecureNote { id, .. } | Self::Unsupported { id, .. } => id,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowseInputError {
    InvalidItemId,
    DuplicateItemId,
}

/// An immutable snapshot for the search-index slot in `VaultService`.
pub struct BrowseCollection {
    items: Vec<BrowseItem>,
    identity: Arc<()>,
}

impl BrowseCollection {
    /// Invalid or repeated IDs reject the entire collection. IDs are compared
    /// exactly. Titles and Secure Note text are preserved verbatim.
    pub fn try_new(mut items: Vec<BrowseItem>) -> Result<Self, BrowseInputError> {
        if items.iter().any(|item| !is_valid_item_id(item.id())) {
            return Err(BrowseInputError::InvalidItemId);
        }

        items.sort_unstable_by(|left, right| left.id().cmp(right.id()));
        if items.windows(2).any(|pair| pair[0].id() == pair[1].id()) {
            return Err(BrowseInputError::DuplicateItemId);
        }

        Ok(Self {
            items,
            identity: Arc::new(()),
        })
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
            let summaries: Vec<_> = collection
                .items
                .iter()
                .enumerate()
                .map(|(position, item)| {
                    let (id, title, kind) = match item {
                        BrowseItem::SecureNote { id, title, .. } => {
                            (id, title, BrowseItemKind::SecureNote)
                        }
                        BrowseItem::Unsupported { id, title, kind } => {
                            (id, title, BrowseItemKind::Unsupported(*kind))
                        }
                    };
                    BrowseSummary {
                        id,
                        title,
                        kind,
                        selection: BrowseSelection {
                            collection_identity: Arc::clone(&collection.identity),
                            position,
                        },
                    }
                })
                .collect();
            publish(&summaries);
            Ok(())
        })
        .ok_or(BrowseError::StaleSession)?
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
