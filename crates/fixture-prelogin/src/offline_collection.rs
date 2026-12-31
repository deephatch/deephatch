use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;
use zeroize::Zeroizing;

use super::{
    MAX_ENCRYPTED_NOTE_BYTES, Object, SecureNote, SyncResponseError, bounded_type_two_framing,
    checked_item_key, decode_sync_document,
};

pub const MAX_SYNC_ITEMS: usize = 32;
const MAX_ITEM_ID_BYTES: usize = 128;
const MAX_ENCRYPTED_TITLE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixtureSyncItemKind {
    SecureNote,
    Login,
    Card,
    Identity,
    SshKey,
}

/// Bounded encrypted fields for an offline fixture item. Unsupported types
/// keep only fields needed for a title-only detail.
pub struct FixtureSyncItem {
    id: String,
    kind: FixtureSyncItemKind,
    encrypted_title: Zeroizing<String>,
    encrypted_note: Option<Zeroizing<String>>,
    encrypted_fields: Vec<(&'static str, Zeroizing<String>)>,
    item_key: Option<Zeroizing<String>>,
}

impl FixtureSyncItem {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub const fn kind(&self) -> FixtureSyncItemKind {
        self.kind
    }

    pub fn encrypted_title(&self) -> &str {
        &self.encrypted_title
    }

    pub fn encrypted_note(&self) -> Option<&str> {
        self.encrypted_note.as_deref().map(String::as_str)
    }

    pub fn encrypted_fields(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.encrypted_fields
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
    }

    pub fn item_key(&self) -> Option<&str> {
        self.item_key.as_deref().map(String::as_str)
    }
}

/// Project a synthetic sync document in memory. All items must pass the
/// wire checks before any item is returned. The response is never used as
/// a source of authentication or unlock material.
pub fn decode_offline_fixture_collection(
    bytes: &[u8],
) -> Result<Vec<FixtureSyncItem>, SyncResponseError> {
    use FixtureSyncItemKind as Kind;
    use SyncResponseError as Error;
    let ciphers = decode_sync_document::<CollectionFields>(bytes)?;
    if !(1..=MAX_SYNC_ITEMS).contains(&ciphers.len()) {
        return Err(Error::NoteSelection);
    }
    let mut seen = BTreeSet::new();
    ciphers
        .into_iter()
        .map(|Object(cipher)| {
            cipher.validate_personal()?;
            let fields = cipher.fields;
            if ["folderId", "archivedDate"]
                .iter()
                .any(|key| fields.extra.get(*key).is_some_and(|v| !v.is_null()))
            {
                return Err(Error::UnsupportedState);
            }
            let kind = match cipher.kind {
                1 => Kind::Login,
                2 => Kind::SecureNote,
                3 => Kind::Card,
                4 => Kind::Identity,
                5 => Kind::SshKey,
                _ => return Err(Error::UnsupportedState),
            };
            if !(1..=MAX_ITEM_ID_BYTES).contains(&fields.id.len())
                || !fields
                    .id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            {
                return Err(Error::InvalidItemId);
            }
            if !seen.insert(fields.id.clone()) {
                return Err(Error::DuplicateItemId);
            }
            if !bounded_type_two_framing(&fields.name, MAX_ENCRYPTED_TITLE_BYTES) {
                return Err(Error::InvalidEncryptedTitle);
            }
            let login = if kind == Kind::Login && fields.notes.is_none() {
                login_fields(&fields.extra)
            } else {
                None
            };
            let encrypted_note = match (kind, fields.secure_note) {
                (Kind::SecureNote, Some(Object(SecureNote { kind: 0 }))) => {
                    let note = fields.notes.ok_or(Error::InvalidEncryptedNote)?;
                    if !bounded_type_two_framing(&note, MAX_ENCRYPTED_NOTE_BYTES) {
                        return Err(Error::InvalidEncryptedNote);
                    }
                    Some(Zeroizing::new(note))
                }
                (Kind::SecureNote, _) | (_, Some(_)) => return Err(Error::UnsupportedState),
                (_, None) => None,
            };
            let mut encrypted_fields = Vec::new();
            let mut include = |key, field: Option<String>| -> Result<(), Error> {
                if let Some(value) = field {
                    if !bounded_type_two_framing(&value, MAX_ENCRYPTED_TITLE_BYTES) {
                        return Err(Error::InvalidEncryptedField);
                    }
                    encrypted_fields.push((key, Zeroizing::new(value)));
                }
                Ok(())
            };
            match (kind, fields.card, fields.identity) {
                (Kind::Card, Some(Object(data)), None) => {
                    include("cardholderName", data.cardholder_name)?;
                    include("brand", data.brand)?;
                    include("number", data.number)?;
                    include("expMonth", data.exp_month)?;
                    include("expYear", data.exp_year)?;
                    include("code", data.code)?;
                }
                (Kind::Identity, None, Some(Object(data))) => {
                    include("firstName", data.first_name)?;
                    include("lastName", data.last_name)?;
                    include("email", data.email)?;
                    include("phone", data.phone)?;
                    include("company", data.company)?;
                    include("address1", data.address1)?;
                    include("city", data.city)?;
                    include("state", data.state)?;
                    include("postalCode", data.postal_code)?;
                    include("country", data.country)?;
                }
                (Kind::Login, None, None) => {
                    if let Some([website, username, password]) = login {
                        include("website", Some(website.into()))?;
                        include("username", Some(username.into()))?;
                        include("password", Some(password.into()))?;
                    }
                }
                (_, None, None) => {}
                _ => return Err(Error::UnsupportedState),
            }
            Ok(FixtureSyncItem {
                encrypted_fields,
                id: fields.id,
                kind,
                encrypted_title: Zeroizing::new(fields.name),
                encrypted_note,
                item_key: checked_item_key(cipher.key)?,
            })
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CollectionFields {
    id: String,
    name: String,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
    notes: Option<String>,
    card: Option<Object<Card>>,
    identity: Option<Object<Identity>>,
    secure_note: Option<Object<SecureNote>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    cardholder_name: Option<String>,
    brand: Option<String>,
    number: Option<String>,
    exp_month: Option<String>,
    exp_year: Option<String>,
    code: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    company: Option<String>,
    address1: Option<String>,
    city: Option<String>,
    state: Option<String>,
    postal_code: Option<String>,
    country: Option<String>,
}

// Restricted subset of Vaultwarden 1.38 legacy user sync. Unsupported
// extensions or incomplete permissions never make a partial Login revealable.
// The shared decoder rejects duplicate keys before this projection.
fn login_fields(extra: &BTreeMap<String, Value>) -> Option<[&str; 3]> {
    for key in ["viewPassword", "edit"] {
        if !extra.get(key)?.as_bool()? {
            return None;
        }
    }
    for key in ["folderId", "archivedDate"] {
        if !extra.get(key)?.is_null() {
            return None;
        }
    }
    let permissions = extra.get("permissions")?.as_object()?;
    if permissions.len() != 2
        || !permissions.get("delete")?.as_bool()?
        || !permissions.get("restore")?.as_bool()?
    {
        return None;
    }
    for (key, value) in extra {
        let supported = match key.as_str() {
            "login" | "viewPassword" | "edit" | "permissions" | "folderId" | "archivedDate" => true,
            "creationDate" | "revisionDate" => value.is_string(),
            "favorite" | "organizationUseTotp" => value.is_boolean(),
            "fields" | "passwordHistory" => empty_list(value),
            "sshKey" | "bankAccount" | "driversLicense" | "passport" => value.is_null(),
            _ => false,
        };
        if !supported {
            return None;
        }
    }
    let login = extra.get("login")?.as_object()?;
    for (key, value) in login {
        let supported = match key.as_str() {
            "username" | "password" | "uri" | "uris" => true,
            "totp" | "passwordRevisionDate" | "autofillOnPageLoad" => value.is_null(),
            "fido2Credentials" => empty_list(value),
            _ => false,
        };
        if !supported {
            return None;
        }
    }
    let [site] = login.get("uris")?.as_array()?.as_slice() else {
        return None;
    };
    let site = site.as_object()?;
    if site.iter().any(|(key, v)| {
        key != "uri" && !(matches!(key.as_str(), "match" | "uriChecksum") && v.is_null())
    }) {
        return None;
    }
    // The legacy serializer mirrors uris[0].uri. Never choose between two
    // conflicting ciphertexts or fall back to the old single URI.
    let website = site.get("uri")?.as_str()?;
    if login.get("uri")?.as_str()? != website {
        return None;
    }
    Some([
        website,
        login.get("username")?.as_str()?,
        login.get("password")?.as_str()?,
    ])
}

fn empty_list(value: &Value) -> bool {
    value.is_null() || value.as_array().is_some_and(Vec::is_empty)
}
