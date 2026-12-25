//! Synthetic sample only. The caller never supplies a complete card number or address.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordArgs<'a> {
    session: &'a str,
    title: &'a str,
    #[serde(borrow)]
    record: Draft<'a>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Draft<'a> {
    Card {
        holder: &'a str,
        digits: &'a str,
        month: &'a str,
        year: &'a str,
    },
    Identity {
        first: &'a str,
        last: &'a str,
        alias: &'a str,
    },
}

fn clean(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

fn numeric(value: &str, width: usize) -> bool {
    value.len() == width && value.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn validated_record(id: String, title: &str, draft: Draft<'_>) -> Option<BrowseItem> {
    if !clean(title) {
        return None;
    }
    let (kind, fields) = match draft {
        Draft::Card {
            holder,
            digits,
            month,
            year,
        } if clean(holder)
            && numeric(digits, 4)
            && numeric(month, 2)
            && ("01"..="12").contains(&month)
            && numeric(year, 4)
            && year.starts_with("20") =>
        {
            (
                RecordKind::Card,
                vec![
                    ("cardholderName".into(), holder.trim().into()),
                    ("number".into(), format!("000000000000{digits}")),
                    ("expMonth".into(), month.into()),
                    ("expYear".into(), year.into()),
                ],
            )
        }
        Draft::Identity { first, last, alias }
            if clean(first)
                && clean(last)
                && (1..=32).contains(&alias.len())
                && alias
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) =>
        {
            (
                RecordKind::Identity,
                vec![
                    ("firstName".into(), first.trim().into()),
                    ("lastName".into(), last.trim().into()),
                    ("email".into(), format!("{alias}@example.invalid")),
                ],
            )
        }
        _ => return None,
    };
    Some(BrowseItem::Record {
        id,
        title: title.trim().to_owned(),
        kind,
        fields,
    })
}

impl DemoOwner {
    pub(super) fn create_record(&mut self, body: &Value) -> Option<Value> {
        let args = RecordArgs::deserialize(body).ok()?;
        self.insert_record(args.session, args.title, args.record)
    }

    pub(super) fn insert_record(
        &mut self,
        session: &str,
        title: &str,
        record: Draft<'_>,
    ) -> Option<Value> {
        let active = self.session.as_mut().filter(|s| s.token == session)?;
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).ok()?;
        let id = format!("session-record-{:032x}", u128::from_be_bytes(nonce));
        let item = validated_record(id.clone(), title, record)?;
        let next = self
            .vault
            .with_session(&active.permit, |_, index| index?.with_added_item(item, 25))??;
        if !self.vault.complete_sync(&active.permit, next) {
            return None;
        }
        active.editable.insert(id.clone());
        active.invalidate_after_change();
        Some(Value::String(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(owner: &mut DemoOwner, body: Value, focused: bool) -> Option<Value> {
        Command::parse("demo_create_record")?.run(owner, &InvokeBody::Json(body), focused)
    }

    #[test]
    fn records_require_current_selection_and_vanish_with_the_session() {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let session = owner.unlock().unwrap()["session"].clone();
        let token = session.as_str().unwrap();
        owner.search(token, "").unwrap();
        owner.select(token, "synthetic-card").unwrap();
        let mut previous = "synthetic-card".to_owned();
        for (record, expected) in [
            (
                json!({"kind":"card","holder":"Test Person","digits":"1234","month":"08","year":"2030"}),
                "0000000000001234",
            ),
            (
                json!({"kind":"identity","first":"Test","last":"Person","alias":"sample"}),
                "sample@example.invalid",
            ),
        ] {
            let body = json!({"session":token,"title":"Shared title","record":record});
            let created = create(&mut owner, body, true).unwrap();
            let id = created.as_str().unwrap();
            assert!(owner.reveal(token, &previous).is_none());
            assert!(owner.select(token, id).is_none());
            let rows = owner.search(token, "shared").unwrap();
            assert!(!rows.to_string().contains(expected));
            assert!(owner.reveal(token, id).is_none());
            owner.select(token, id).unwrap();
            let detail = owner.reveal(token, id).unwrap();
            assert_eq!(detail["note"], "");
            assert!(
                detail["fields"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|field| field["value"] == expected)
            );
            previous = id.into();
        }
        owner.lock();
        assert!(owner.reveal(token, &previous).is_none());
        let next = owner.unlock().unwrap();
        assert_eq!(
            owner
                .search(next["session"].as_str().unwrap(), "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            6
        );
    }

    #[test]
    fn validation_and_stale_sessions_cannot_publish() {
        let mut owner = DemoOwner::default();
        let session = owner.unlock().unwrap()["session"].clone();
        let body = json!({"session":session,"title":"Sample","record":{"kind":"card","holder":"Test","digits":"0123","month":"12","year":"2000"}});
        assert!(create(&mut owner, body.clone(), true).is_none());
        owner.document_ready = true;
        assert!(create(&mut owner, body.clone(), false).is_none());
        for (key, value) in [
            ("month", "00"),
            ("month", "13"),
            ("year", "2e03"),
            ("year", "1999"),
            ("holder", " "),
            ("digits", "12345"),
            ("digits", "1e03"),
            ("unknown", "x"),
            ("alias", "test"),
        ] {
            let mut bad = body.clone();
            bad["record"][key] = json!(value);
            assert!(create(&mut owner, bad, true).is_none());
        }
        let mut bad = body.clone();
        bad["record"] = json!({"kind":"identity","first":"First","last":"Last","alias":"x@host"});
        assert!(create(&mut owner, bad, true).is_none());
        for _ in 0..19 {
            assert!(create(&mut owner, body.clone(), true).is_some());
        }
        assert!(create(&mut owner, body.clone(), true).is_none());
        owner.lock();
        owner.unlock().unwrap();
        assert!(create(&mut owner, body, true).is_none());
    }
}
