//! Exact fixture shapes only. The general archive planner still defers these types.
use super::{INVALID, Kind, Object, PreviewError, SessionNote};
use crate::{LossCode, LossCounts};
use serde::Deserialize;

/// Private session material. Deliberately no Debug or serialization.
pub enum SessionItem {
    SecureNote(SessionNote),
    Login {
        title: String,
        website: String,
        username: String,
        password: String,
    },
    Card {
        title: String,
        holder: String,
        digits: String,
        month: String,
        year: String,
    },
    Identity {
        title: String,
        first: String,
        last: String,
        alias: String,
    },
}

fn clean(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text.trim() == text
        && !text.chars().any(char::is_control)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Card {
    cardholder_name: String,
    number: String,
    exp_month: String,
    exp_year: String,
}

impl Card {
    pub(super) fn validate(self, title: String) -> Result<SessionItem, PreviewError> {
        let digits = self.number.strip_prefix("000000000000").ok_or(INVALID)?;
        if !clean(&title)
            || !clean(&self.cardholder_name)
            || digits.len() != 4
            || self.exp_month.len() != 2
            || self.exp_year.len() != 4
            || !digits
                .bytes()
                .chain(self.exp_month.bytes())
                .chain(self.exp_year.bytes())
                .all(|b| b.is_ascii_digit())
            || !("01"..="12").contains(&self.exp_month.as_str())
            || !self.exp_year.starts_with("20")
        {
            return Err(INVALID);
        }
        Ok(SessionItem::Card {
            title,
            holder: self.cardholder_name,
            digits: digits.to_owned(),
            month: self.exp_month,
            year: self.exp_year,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Identity {
    first_name: String,
    last_name: Option<String>,
    email: Option<String>,
}

impl Identity {
    pub(super) fn validate(self, title: String) -> Result<Option<SessionItem>, PreviewError> {
        // The original incomplete identity stays unsupported.
        let (Some(last), Some(email)) = (self.last_name, self.email) else {
            return Ok(None);
        };
        let alias = email.strip_suffix("@example.invalid").ok_or(INVALID)?;
        if !clean(&title)
            || !clean(&self.first_name)
            || !clean(&last)
            || !(1..=32).contains(&alias.len())
            || !alias
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(INVALID);
        }
        Ok(Some(SessionItem::Identity {
            title,
            first: self.first_name,
            last,
            alias: alias.to_owned(),
        }))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Section {
    fields: [Object<Field>; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    id: String,
    value: Object<FieldValue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum FieldValue {
    String(String),
    CreditCardNumber(String),
    MonthYear(u32),
}

impl Section {
    // Account for exactly the category, title and three fields that the
    // general planner does not map. Any additional loss blocks handoff.
    pub(super) fn check_losses(&self, losses: &LossCounts) -> Result<(), PreviewError> {
        let expected = [
            (LossCode::UnsupportedCategory, 1),
            (LossCode::UnmappedOverviewField, 1),
            (LossCode::UnmappedSectionField, 3),
        ];
        if losses.iter().count() != expected.len()
            || expected.iter().any(|&(code, n)| losses.count(code) != n)
        {
            return Err(INVALID);
        }
        Ok(())
    }

    pub(super) fn validate(self, kind: Kind, title: String) -> Result<SessionItem, PreviewError> {
        let [Object(a), Object(b), Object(c)] = self.fields;
        let ids = (a.id.as_str(), b.id.as_str(), c.id.as_str());
        let values = (a.value.0, b.value.0, c.value.0);
        use FieldValue::{CreditCardNumber, MonthYear, String as Text};
        match (kind, ids, values) {
            (
                Kind::Card,
                ("cardholder", "ccnum", "expiry"),
                (Text(cardholder_name), CreditCardNumber(number), MonthYear(date)),
            ) if (200001..=209912).contains(&date) => Card {
                cardholder_name,
                number,
                exp_month: format!("{:02}", date % 100),
                exp_year: (date / 100).to_string(),
            }
            .validate(title),
            (
                Kind::Identity,
                ("firstname", "lastname", "email"),
                (Text(first_name), Text(last), Text(email)),
            ) => Identity {
                first_name,
                last_name: Some(last),
                email: Some(email),
            }
            .validate(title)?
            .ok_or(INVALID),
            _ => Err(INVALID),
        }
    }
}

// Require a single canonical inert URL. Return only the editor's site label.
// No trimming, URL rewriting, decoding or password normalization.
fn login(
    title: String,
    url: String,
    username: String,
    password: String,
) -> Result<SessionItem, PreviewError> {
    let website = url
        .strip_prefix("https://")
        .and_then(|s| s.strip_suffix(".example.invalid"))
        .ok_or(INVALID)?;
    if !clean(&title)
        || !clean(&password)
        || !(1..=32).contains(&website.len())
        || website.starts_with('-')
        || website.ends_with('-')
        || !website
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || !(1..=32).contains(&username.len())
        || !username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(INVALID);
    }
    Ok(SessionItem::Login {
        title,
        website: website.to_owned(),
        username,
        password,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BitwardenLogin {
    username: Option<String>,
    password: Option<String>,
    uris: Option<[Object<Uri>; 1]>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Uri {
    uri: String,
}

impl BitwardenLogin {
    pub(super) fn validate(self, title: String) -> Result<Option<SessionItem>, PreviewError> {
        let Some([Object(uri)]) = self.uris else {
            return Ok(None);
        };
        login(
            title,
            uri.uri,
            self.username.ok_or(INVALID)?,
            self.password.ok_or(INVALID)?,
        )
        .map(Some)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Url {
    url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LoginField {
    designation: String,
    value: String,
}

impl Url {
    pub(super) fn validate(
        self,
        title: String,
        fields: Vec<Object<LoginField>>,
    ) -> Result<SessionItem, PreviewError> {
        let [Object(user), Object(password)] = fields.try_into().map_err(|_| INVALID)?;
        if user.designation != "username" || password.designation != "password" {
            return Err(INVALID);
        }
        login(title, self.url, user.value, password.value)
    }
}
