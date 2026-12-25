//! Narrow projection of the version 3 JSON. Never construct a full value tree.

use std::{fmt, marker::PhantomData};

use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor, value::MapAccessDeserializer},
};

use crate::{
    MAX_REVIEW_ITEMS, Preview, PreviewError as E, ReviewItem, ReviewReasons, ReviewReport,
};

const MAX_DEPTH: usize = 32;

// Derived structs also accept positional arrays. The documented dictionaries
// here are always JSON objects, including the nested account/vault/item lists.
pub(super) struct Object<T>(pub(super) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(ObjectVisitor(PhantomData))
    }
}

#[derive(Deserialize)]
struct Attributes {
    version: u64,
}

#[derive(Deserialize)]
pub(super) struct Data<T> {
    accounts: Vec<Object<Account<T>>>,
}

#[derive(Deserialize)]
struct Account<T> {
    vaults: Vec<Object<Vault<T>>>,
}

#[derive(Deserialize)]
struct Vault<T> {
    items: Vec<T>,
}

impl<T> Data<T> {
    pub(super) fn into_items(self) -> impl Iterator<Item = T> {
        self.accounts
            .into_iter()
            .flat_map(|Object(account)| account.vaults)
            .flat_map(|Object(vault)| vault.items)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    #[serde(deserialize_with = "category")]
    category_uuid: Category,
    #[serde(deserialize_with = "state")]
    state: State,
    #[serde(default)]
    trashed: bool,
    details: Option<Object<Details>>,
    file: Option<Object<Empty>>,
    attachments: Option<Vec<IgnoredAny>>,
}

#[derive(Deserialize)]
struct Empty {}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Details {
    document_attributes: Option<Object<Empty>>,
    attachments: Option<Vec<IgnoredAny>>,
    password_history: Option<Vec<IgnoredAny>>,
    sections: Option<Vec<Object<Section>>>,
}

#[derive(Deserialize)]
struct Section {
    fields: Option<Vec<IgnoredAny>>,
}

#[derive(Clone, Copy)]
enum Category {
    Login,
    CreditCard,
    SecureNote,
    Identity,
    Unclassified,
}

#[derive(Clone, Copy)]
enum State {
    Active,
    Archived,
    Trashed,
}

fn category<'de, D: Deserializer<'de>>(d: D) -> Result<Category, D::Error> {
    classify(d, |code| {
        Some(match code {
            "001" => Category::Login,
            "002" => Category::CreditCard,
            "003" => Category::SecureNote,
            "004" => Category::Identity,
            _ => Category::Unclassified,
        })
    })
}

fn state<'de, D: Deserializer<'de>>(d: D) -> Result<State, D::Error> {
    classify(d, |value| match value {
        "active" => Some(State::Active),
        "archived" => Some(State::Archived),
        "trashed" => Some(State::Trashed),
        _ => None,
    })
}

fn classify<'de, D: Deserializer<'de>, T>(
    d: D,
    classify: fn(&str) -> Option<T>,
) -> Result<T, D::Error> {
    struct StringVisitor<T>(fn(&str) -> Option<T>);
    impl<T> Visitor<'_> for StringVisitor<T> {
        type Value = T;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an inventory string")
        }

        fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
            (self.0)(value).ok_or_else(|| E::custom("unrecognized inventory value"))
        }
    }
    d.deserialize_str(StringVisitor(classify))
}

pub(super) fn check_version(bytes: &[u8]) -> Result<(), E> {
    std::str::from_utf8(bytes).map_err(|_| E::InvalidExportAttributes)?;
    check_depth(bytes)?;
    let Object(attrs): Object<Attributes> =
        serde_json::from_slice(bytes).map_err(|_| E::InvalidExportAttributes)?;
    if attrs.version != 3 {
        return Err(E::UnsupportedExportVersion);
    }
    Ok(())
}

pub(super) fn inventory(
    bytes: &[u8],
    archive_files: usize,
    include_review: bool,
) -> Result<ReviewReport, E> {
    std::str::from_utf8(bytes).map_err(|_| E::InvalidExportData)?;
    check_depth(bytes)?;
    let data = parse_data::<Object<Item>>(bytes)?;
    let mut report = ReviewReport {
        preview: Preview {
            archive_files,
            accounts: data.accounts.len(),
            ..Preview::default()
        },
        ..ReviewReport::default()
    };
    let preview = &mut report.preview;
    let mut ordinal = 0;
    for Object(account) in data.accounts {
        preview.vaults += account.vaults.len();
        for Object(vault) in account.vaults {
            for Object(item) in vault.items {
                ordinal += 1;
                let mut reasons = ReviewReasons {
                    not_active: item.trashed || !matches!(item.state, State::Active),
                    unclassified_category: matches!(item.category_uuid, Category::Unclassified),
                    files_referenced: item.file.is_some() || has_entries(item.attachments),
                    ..ReviewReasons::default()
                };
                match (item.trashed, item.state) {
                    (true, _) | (_, State::Trashed) => preview.trashed_items += 1,
                    (false, State::Active) => preview.active_items += 1,
                    (false, State::Archived) => preview.archived_items += 1,
                }
                match item.category_uuid {
                    Category::Login => preview.items.login += 1,
                    Category::CreditCard => preview.items.credit_card += 1,
                    Category::SecureNote => preview.items.secure_note += 1,
                    Category::Identity => preview.items.identity += 1,
                    Category::Unclassified => preview.items.unclassified += 1,
                }
                if let Some(Object(details)) = item.details {
                    reasons.files_referenced |=
                        details.document_attributes.is_some() || has_entries(details.attachments);
                    reasons.password_history = has_entries(details.password_history);
                    reasons.section_fields = details.sections.is_some_and(|sections| {
                        sections
                            .into_iter()
                            .any(|Object(section)| has_entries(section.fields))
                    });
                }
                preview.warnings.items_with_documents_or_attachments +=
                    usize::from(reasons.files_referenced);
                preview.warnings.items_with_password_history +=
                    usize::from(reasons.password_history);
                preview.warnings.items_with_section_fields += usize::from(reasons.section_fields);
                preview.warnings.items_unknown_category +=
                    usize::from(reasons.unclassified_category);
                if include_review && reasons != ReviewReasons::default() {
                    if report.items.len() < MAX_REVIEW_ITEMS {
                        report.items.push(ReviewItem { ordinal, reasons });
                    } else {
                        report.omitted += 1;
                    }
                }
            }
        }
    }
    Ok(report)
}

pub(super) fn parse_data<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<Data<T>, E> {
    let Object(data) = serde_json::from_slice(bytes).map_err(|_| E::InvalidExportData)?;
    Ok(data)
}

fn has_entries<T>(values: Option<Vec<T>>) -> bool {
    values.is_some_and(|values| !values.is_empty())
}

/// The JSON decoder handles grammar. Preflight imposes the same nesting cap
/// on skipped values as on those projected, ignoring brackets in JSON strings.
pub(super) fn check_depth(bytes: &[u8]) -> Result<(), E> {
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);
    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'[' | b'{' => {
                    depth += 1;
                    if depth > MAX_DEPTH {
                        return Err(E::ExportDepthExceeded);
                    }
                }
                b']' | b'}' => depth = depth.saturating_sub(1),
                _ => (),
            }
        }
    }
    Ok(())
}
