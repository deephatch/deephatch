//! Off-by-default one-shot read-only sync probe for the designated synthetic
//! loopback fixture. A successful result means only that the same-attempt
//! bounded token exchange was followed by one bounded authorized
//! `GET /api/sync?excludeDomains=true` whose body matched the pinned shape for
//! exactly one personal, active, encrypted Secure Note. No decryption, SDK,
//! vault access, or live sign-in is involved, and no token or raw JSON is
//! returned. The separate live-multi feature reuses the same bounded exchange
//! with its own origin and projects all encrypted items before returning.
use std::{collections::BTreeSet, time::Instant};

use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};
use ureq::http::HeaderValue;
use zeroize::Zeroizing;

use super::{
    ExchangePlan, HttpTransportError, PlanMethod, REQUEST_TIMEOUT, ROUNDTRIP_ACCOUNT,
    bounded_exchange,
};
use crate::token::{FixturePasswordAttempt, KdfParameters, TokenTransportError};

#[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
#[path = "offline_collection.rs"]
mod offline_collection;
#[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
pub use offline_collection::{
    FixtureSyncItem, FixtureSyncItemKind, MAX_SYNC_ITEMS, decode_offline_fixture_collection,
};

/// The fixed sync path on the token exchange's pinned loopback origin.
pub(crate) const SYNC_FIXTURE_PATH: &str = "/api/sync?excludeDomains=true";
/// Hard streaming cap for the sync body, applied before parsing.
pub(crate) const MAX_SYNC_RESPONSE_BYTES: usize = 64 * 1024;
/// RFC 6750 `b64token` upper bound for the synthetic bearer.
const MAX_BEARER_TOKEN_BYTES: usize = 4096;
/// Conservative caps for encrypted note and item-key strings.
const MAX_ENCRYPTED_NOTE_BYTES: usize = 32 * 1024;
const MAX_ITEM_KEY_BYTES: usize = 4096;

/// The one authorized sync URL, derived from the pinned token URL so the
/// origin can never diverge from the attempt's token origin.
pub(crate) fn sync_fixture_url() -> std::borrow::Cow<'static, str> {
    sync_url_from_token(deephatch_prelogin::fixture_login::PASSWORD_TOKEN_URL)
}

pub(super) fn sync_url_from_token(url: &'static str) -> std::borrow::Cow<'static, str> {
    url.split_once("/identity/")
        .map_or(std::borrow::Cow::Borrowed(""), |(origin, _)| {
            format!("{origin}{SYNC_FIXTURE_PATH}").into()
        })
}

/// Categorized failures only: no bearer, response text, URL, identifiers, or
/// lower-level errors are retained.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncTransportError {
    Token(TokenTransportError),
    /// The validated token document yielded no unambiguous, well-shaped
    /// bearer. No sync request is made.
    BearerRejected,
    ExpiredAttempt,
    RequestFailed,
    UnexpectedStatus,
    UnexpectedContentType,
    UnexpectedEncoding,
    ResponseTooLarge,
    BodyReadFailed,
    Rejected(SyncResponseError),
}

/// Categorized sync-document failures only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyncResponseError {
    InvalidResponse,
    ProfileMismatch,
    UnsupportedState,
    NoteSelection,
    InvalidEncryptedNote,
    InvalidItemKey,
    #[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
    InvalidEncryptedTitle,
    #[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
    InvalidEncryptedField,
    #[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
    InvalidItemId,
    #[cfg(feature = "vaultwarden-offline-multi-sync-fixture")]
    DuplicateItemId,
}

/// One successful one-shot exchange-plus-sync. Opaque by design: the result
/// carries the already-validated unlock material plus the single selected
/// encrypted note and its optional item key. No bearer, refresh token, raw
/// JSON, or plaintext is retained.
///
/// ```compile_fail
/// fn require_debug<T: std::fmt::Debug>() {}
/// require_debug::<deephatch_fixture_prelogin::sync::FixtureSyncRead>();
/// ```
///
/// ```compile_fail
/// fn require_serializable<T: serde::Serialize>() {}
/// require_serializable::<deephatch_fixture_prelogin::sync::FixtureSyncRead>();
/// ```
pub struct FixtureSyncRead {
    unlock: deephatch_prelogin::fixture_login::FixtureUnlock,
    encrypted_note: Zeroizing<String>,
    item_key: Option<Zeroizing<String>>,
}

impl FixtureSyncRead {
    pub(crate) fn new(
        unlock: deephatch_prelogin::fixture_login::FixtureUnlock,
        encrypted_note: Zeroizing<String>,
        item_key: Option<Zeroizing<String>>,
    ) -> Self {
        Self {
            unlock,
            encrypted_note,
            item_key,
        }
    }

    /// The unlock material already validated with the token exchange.
    pub const fn unlock(&self) -> &deephatch_prelogin::fixture_login::FixtureUnlock {
        &self.unlock
    }

    /// The encrypted notes string of the single selected note. Not plaintext.
    pub fn encrypted_note(&self) -> &str {
        &self.encrypted_note
    }

    /// The optional per-item key, when the sync document carries one. It is
    /// never discarded silently.
    pub fn item_key(&self) -> Option<&str> {
        self.item_key.as_deref().map(String::as_str)
    }
}

/// One blocking exchange, pinned to the disposable multi-item TLS origin.
/// The standing one-note API cannot select this origin or access this decoder.
#[cfg(feature = "vaultwarden-live-multi-sync-fixture")]
pub fn fetch_multi_collection(
    ca_pem: &[u8],
    derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
) -> Result<
    (
        deephatch_prelogin::fixture_login::FixtureUnlock,
        Vec<FixtureSyncItem>,
    ),
    SyncTransportError,
> {
    FixturePasswordAttempt::begin_at(crate::token::FixtureOrigin::Multi, ca_pem)?
        .exchange_projection(Instant::now, derive, decode_offline_fixture_collection)
}

impl FixturePasswordAttempt {
    /// Consume the attempt with one token exchange, then use the resulting
    /// bearer exactly once for one bounded read-only sync GET at the same
    /// fixed loopback origin and trust anchor. No retry, redirect, proxy, or
    /// arbitrary path. An invalid or ambiguous token document, an
    /// oversized/invalid bearer, or expiry prevents the sync request. This
    /// blocking operation must not run on a UI thread.
    pub fn exchange_and_sync(
        self,
        derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
    ) -> Result<FixtureSyncRead, SyncTransportError> {
        self.exchange_and_sync_with_clock(Instant::now, derive)
    }

    fn exchange_and_sync_with_clock(
        self,
        now: impl FnMut() -> Instant,
        derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
    ) -> Result<FixtureSyncRead, SyncTransportError> {
        let (unlock, selected) = self.exchange_projection(now, derive, decode_sync)?;
        Ok(FixtureSyncRead::new(
            unlock,
            selected.note,
            selected.item_key,
        ))
    }

    fn exchange_projection<T>(
        self,
        mut now: impl FnMut() -> Instant,
        derive: impl FnOnce(KdfParameters, &str) -> Result<Zeroizing<[u8; 32]>, ()>,
        decode: impl FnOnce(&[u8]) -> Result<T, SyncResponseError>,
    ) -> Result<(deephatch_prelogin::fixture_login::FixtureUnlock, T), SyncTransportError> {
        // The attempt is consumed: this one-shot flow is its only use.
        let (prelogin, origin, trust, expires_at) = self.sync_parts();
        let (unlock, bearer) = crate::token::exchange_parts(
            prelogin,
            origin,
            trust,
            expires_at,
            &mut now,
            derive,
            private_access_token,
        )
        .map_err(SyncTransportError::Token)?;
        let authorization = authorization_header(bearer.as_deref().map(String::as_str))?;
        drop(bearer);
        // One GET, inside the attempt's remaining absolute expiry.
        let now = now();
        if now >= expires_at {
            return Err(SyncTransportError::ExpiredAttempt);
        }
        let timeout = REQUEST_TIMEOUT.min(expires_at.duration_since(now));
        let mut body = Zeroizing::new(Vec::with_capacity(MAX_SYNC_RESPONSE_BYTES + 1));
        bounded_exchange(
            ExchangePlan {
                endpoint: origin.sync(),
                trust,
                method: PlanMethod::AuthorizedSync(authorization),
                body: &[],
                content_type: "",
                cap: MAX_SYNC_RESPONSE_BYTES,
                timeout,
            },
            &mut body,
        )?;
        let projected = decode(&body).map_err(SyncTransportError::Rejected)?;
        Ok((unlock, projected))
    }
}

/// Build the sensitive `Authorization: Bearer <token>` header value from an
/// owned, zeroized-on-drop buffer. The header and every HTTP/TLS parser copy
/// are outside our ownership and are disclosed in the README; nothing else
/// retains the bearer.
fn authorization_header(bearer: Option<&str>) -> Result<HeaderValue, SyncTransportError> {
    let bearer = bearer.ok_or(SyncTransportError::BearerRejected)?;
    if !is_b64token(bearer) {
        return Err(SyncTransportError::BearerRejected);
    }
    let mut owned = Zeroizing::new(Vec::with_capacity("Bearer ".len() + bearer.len()));
    owned.extend_from_slice(b"Bearer ");
    owned.extend_from_slice(bearer.as_bytes());
    let mut value =
        HeaderValue::from_bytes(&owned).map_err(|_| SyncTransportError::BearerRejected)?;
    value.set_sensitive(true);
    Ok(value)
}

/// RFC 6750 `b64token`: `1*( ALPHA / DIGIT / "-" / "." / "_" / "~" / "+" / "/" )
/// *"="`, bounded to 4096 bytes. Whitespace and control characters are
/// rejected by construction.
fn is_b64token(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_BEARER_TOKEN_BYTES {
        return false;
    }
    let core = match bytes.iter().position(|byte| *byte == b'=') {
        Some(pad_start) => &bytes[..pad_start],
        None => bytes,
    };
    !core.is_empty()
        && core.iter().all(|byte| {
            matches!(
                byte,
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'+' | b'/'
            )
        })
        && bytes[core.len()..].iter().all(|byte| *byte == b'=')
}

impl From<TokenTransportError> for SyncTransportError {
    fn from(error: TokenTransportError) -> Self {
        Self::Token(error)
    }
}

impl From<HttpTransportError> for SyncTransportError {
    fn from(error: HttpTransportError) -> Self {
        match error {
            HttpTransportError::RequestFailed => Self::RequestFailed,
            HttpTransportError::UnexpectedStatus => Self::UnexpectedStatus,
            HttpTransportError::UnexpectedContentType => Self::UnexpectedContentType,
            HttpTransportError::UnexpectedEncoding => Self::UnexpectedEncoding,
            HttpTransportError::ResponseTooLarge => Self::ResponseTooLarge,
            HttpTransportError::BodyReadFailed => Self::BodyReadFailed,
        }
    }
}

/// The private bearer read: never public, never stringified beyond the header
/// buffer. The token document must already be validator-clean, contain no
/// duplicate keys anywhere, and carry exactly one `access_token`.
fn private_access_token(bytes: &[u8]) -> Option<Zeroizing<String>> {
    reject_duplicate_keys(bytes).ok()?;
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let token = deserializer.deserialize_map(AccessTokenVisitor).ok()??;
    deserializer.end().ok()?;
    Some(token)
}

struct AccessTokenVisitor;

impl<'de> Visitor<'de> for AccessTokenVisitor {
    type Value = Option<Zeroizing<String>>;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the validated token document")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut token = None;
        while let Some(key) = map.next_key::<String>()? {
            if key == "access_token" {
                if token.is_some() {
                    return Err(serde::de::Error::duplicate_field("access_token"));
                }
                token = Some(Zeroizing::new(map.next_value::<String>()?));
            } else {
                let _: IgnoredAny = map.next_value()?;
            }
        }
        Ok(token)
    }
}

/// Reject any repeated key anywhere in one bounded JSON document. Applied to
/// both the token document and the sync body so no relevant field can be
/// shadowed by a duplicate.
fn reject_duplicate_keys(bytes: &[u8]) -> Result<(), ()> {
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    NoDuplicateKeys::deserialize(&mut deserializer).map_err(|_| ())?;
    deserializer.end().map_err(|_| ())
}

struct NoDuplicateKeys;

impl<'de> Deserialize<'de> for NoDuplicateKeys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(NoDuplicateKeysVisitor)
    }
}

struct NoDuplicateKeysVisitor;

impl<'de> Visitor<'de> for NoDuplicateKeysVisitor {
    type Value = NoDuplicateKeys;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON document without duplicate keys")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut seen = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key) {
                return Err(serde::de::Error::custom("duplicate key"));
            }
            let _: NoDuplicateKeys = map.next_value()?;
        }
        Ok(NoDuplicateKeys)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while seq.next_element::<NoDuplicateKeys>()?.is_some() {}
        Ok(NoDuplicateKeys)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(NoDuplicateKeys)
    }
}

/// Selected sync material before it is combined with the attempt's unlock.
struct SelectedNote {
    note: Zeroizing<String>,
    item_key: Option<Zeroizing<String>>,
}

/// Validate the sync document against the pinned Vaultwarden 1.37.5
/// `/sync?excludeDomains=true` shape (`src/api/core/ciphers.rs`, sync handler)
/// for exactly one personal, active Secure Note of the fixed synthetic
/// profile. Strict map-only projection: unknown fields, positional data, and
/// duplicate keys are rejected; `userDecryption` metadata is required by the
/// wire shape but never read.
fn decode_sync(bytes: &[u8]) -> Result<SelectedNote, SyncResponseError> {
    use SyncResponseError as Error;
    let ciphers = decode_sync_document::<NoteFields>(bytes)?;
    let [Object(cipher)] = ciphers.try_into().map_err(|_| Error::NoteSelection)?;
    cipher.validate_personal()?;
    let note = cipher.fields;
    if cipher.kind != 2 || note.secure_note.0.kind != 0 {
        return Err(Error::UnsupportedState);
    }
    if !bounded_type_two_framing(&note.notes, MAX_ENCRYPTED_NOTE_BYTES) {
        return Err(Error::InvalidEncryptedNote);
    }
    Ok(SelectedNote {
        note: Zeroizing::new(note.notes),
        item_key: checked_item_key(cipher.key)?,
    })
}

fn decode_sync_document<T: for<'de> Deserialize<'de>>(
    bytes: &[u8],
) -> Result<Vec<Object<Cipher<T>>>, SyncResponseError> {
    use SyncResponseError as Error;
    if bytes.len() > MAX_SYNC_RESPONSE_BYTES {
        return Err(Error::InvalidResponse);
    }
    reject_duplicate_keys(bytes).map_err(|_| Error::InvalidResponse)?;
    let Object(wire): Object<Sync<T>> =
        serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
    if wire.object != "sync" {
        return Err(Error::InvalidResponse);
    }
    if wire.profile.0.email != ROUNDTRIP_ACCOUNT || wire.profile.0.object != "profile" {
        return Err(Error::ProfileMismatch);
    }
    if wire.domains.is_some()
        || !wire.profile.0.organizations.is_empty()
        || !wire.folders.is_empty()
        || !wire.collections.is_empty()
        || !wire.policies.is_empty()
        || !wire.policies_new.is_empty()
        || !wire.sends.is_empty()
    {
        return Err(Error::UnsupportedState);
    }
    Ok(wire.ciphers)
}

fn checked_item_key(key: Option<String>) -> Result<Option<Zeroizing<String>>, SyncResponseError> {
    match key {
        Some(key) if bounded_type_two_framing(&key, MAX_ITEM_KEY_BYTES) => {
            Ok(Some(Zeroizing::new(key)))
        }
        Some(_) => Err(SyncResponseError::InvalidItemKey),
        None => Ok(None),
    }
}

// Only validate the envelope framing. No encryption, key parsing, or MAC
// check. `iv` is 16 bytes, data is nonempty block-aligned, tag is 32 bytes.
fn bounded_type_two_framing(value: &str, cap: usize) -> bool {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if value.is_empty() || value.len() > cap {
        return false;
    }
    let Some(body) = value.strip_prefix("2.") else {
        return false;
    };
    let mut fields = body.split('|');
    let (Some(iv), Some(data), Some(tag), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    let (Ok(iv), Ok(data), Ok(tag)) = (
        STANDARD.decode(iv),
        STANDARD.decode(data),
        STANDARD.decode(tag),
    ) else {
        return false;
    };
    iv.len() == 16 && !data.is_empty() && data.len() % 16 == 0 && tag.len() == 32
}

// Serde's derived struct visitor can also accept positional sequences. Force
// map syntax at each object boundary before it sees the typed fields.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct MapOnly<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for MapOnly<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(MapOnly(std::marker::PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sync<T> {
    profile: Object<Profile>,
    folders: Vec<IgnoredAny>,
    collections: Vec<IgnoredAny>,
    policies: Vec<IgnoredAny>,
    #[serde(rename = "policiesNew")]
    policies_new: Vec<IgnoredAny>,
    ciphers: Vec<Object<Cipher<T>>>,
    /// With `excludeDomains=true` the pinned server sends `null`.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    domains: Option<IgnoredAny>,
    sends: Vec<IgnoredAny>,
    /// Wire-required metadata that this transport never reads.
    #[serde(rename = "userDecryption")]
    _user_decryption: IgnoredAny,
    object: String,
}

// Keep the structural checks strict, while projecting only needed fields from
// the profile and cipher objects; the pinned server emits additional metadata.
#[derive(Deserialize)]
struct Profile {
    email: String,
    object: String,
    organizations: Vec<IgnoredAny>,
}

#[derive(Deserialize)]
struct Cipher<T> {
    object: String,
    #[serde(rename = "type")]
    kind: i64,
    // These fields are present as null in the pinned shape; absence must
    // not silently become a personal, active item with no attachments.
    #[serde(
        rename = "organizationId",
        deserialize_with = "Deserialize::deserialize"
    )]
    organization_id: Option<String>,
    #[serde(rename = "deletedDate", deserialize_with = "Deserialize::deserialize")]
    deleted_date: Option<String>,
    reprompt: i64,
    key: Option<String>,
    /// A note with attachments is outside the proof.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    attachments: Option<Vec<IgnoredAny>>,
    #[serde(rename = "collectionIds")]
    collection_ids: Vec<String>,
    #[serde(flatten)]
    fields: T,
}

impl<T> Cipher<T> {
    fn validate_personal(&self) -> Result<(), SyncResponseError> {
        if self.object != "cipherDetails"
            || self.organization_id.is_some()
            || self.deleted_date.is_some()
            || self.reprompt != 0
            || self
                .attachments
                .as_ref()
                .is_some_and(|items| !items.is_empty())
            || !self.collection_ids.is_empty()
        {
            return Err(SyncResponseError::UnsupportedState);
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct NoteFields {
    notes: String,
    #[serde(rename = "secureNote")]
    secure_note: Object<SecureNote>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SecureNote {
    #[serde(rename = "type")]
    kind: i64,
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
