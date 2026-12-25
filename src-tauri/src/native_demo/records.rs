//! Synthetic sample only. Construct inert example sites and addresses natively.
use super::*;

use deephatch_core::vault_browse::SampleSchema;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Draft<'a> {
    // Parsed separately so only the fixed native schema can assign labels.
    #[serde(skip)]
    Structured {
        schema: SampleSchema,
        values: &'a [Value],
    },
    SamplePassword {
        password: &'a str,
    },
    SampleLogin {
        website: &'a str,
        username: &'a str,
        password: &'a str,
    },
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

impl<'a> Draft<'a> {
    pub(super) fn parse(record: &'a Value) -> Option<Self> {
        let fields = record.as_object()?;
        if let Some(schema) = SampleSchema::from_wire(fields.get("kind")?.as_str()?) {
            let values = fields.get("values")?.as_array()?;
            return (fields.len() == 2 && values.len() == schema.labels().len())
                .then_some(Self::Structured { schema, values });
        }
        Self::deserialize(record).ok()
    }
}

fn clean(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 128 && !value.chars().any(char::is_control)
}

fn site_label(value: &str) -> bool {
    (1..=32).contains(&value.len())
        && !value.starts_with('-')
        && !value.ends_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn numeric(value: &str, width: usize) -> bool {
    value.len() == width && value.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn validated_record(id: String, title: &str, draft: Draft<'_>) -> Option<BrowseItem> {
    if !clean(title) {
        return None;
    }
    let (kind, fields) = match draft {
        Draft::Structured { schema, values } if values.len() == schema.labels().len() => {
            let fields = schema
                .labels()
                .iter()
                .zip(values)
                .map(|(label, value)| {
                    let value = value.as_str()?;
                    clean(value).then(|| ((*label).to_owned(), value.to_owned()))
                })
                .collect::<Option<Vec<_>>>()?;
            (RecordKind::Structured(schema), fields)
        }
        Draft::SamplePassword { password } if clean(password) => (
            RecordKind::SamplePassword,
            vec![("password".into(), password.into())],
        ),
        Draft::SampleLogin {
            website,
            username,
            password,
        } if site_label(website)
            && (1..=32).contains(&username.len())
            && username
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            && clean(password) =>
        {
            (
                RecordKind::SampleLogin,
                vec![
                    (
                        "website".into(),
                        format!("https://{website}.example.invalid"),
                    ),
                    ("username".into(), username.into()),
                    ("password".into(), password.into()),
                ],
            )
        }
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
        let args = body.as_object()?;
        if args.len() != 3 {
            return None;
        }
        self.insert_record(
            args.get("session")?.as_str()?,
            args.get("title")?.as_str()?,
            Draft::parse(args.get("record")?)?,
        )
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
            (
                json!({"kind":"sample_login","website":"sample-site","username":"sample.user","password":" demo-pass "}),
                "https://sample-site.example.invalid",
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
    fn standalone_password_is_private_until_selected_and_revealed() {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let opened = owner.unlock().unwrap();
        let session = opened["session"].as_str().unwrap();
        let request = json!({"session":session,"title":"Practice","record":{
            "kind":"sample_password","password":" fictional-phrase "}});
        assert!(create(&mut owner, request.clone(), false).is_none());
        for record in [
            json!({"kind":"sample_password"}),
            json!({"kind":"password","password":"example"}),
            json!({"kind":"sample_password","password":7}),
            json!({"kind":"sample_password","password":"  "}),
            json!({"kind":"sample_password","password":"x\u{0085}"}),
            json!({"kind":"sample_password","password":"é".repeat(65)}),
            json!({"kind":"sample_password","password":"example","username":"extra"}),
            json!({"kind":"sample_password","password":"example","website":"extra"}),
            json!({"kind":"sample_password","password":"example","otp":"extra"}),
        ] {
            let mut invalid = request.clone();
            invalid["record"] = record;
            assert!(create(&mut owner, invalid, true).is_none());
        }
        let id = create(&mut owner, request.clone(), true).unwrap();
        let id = id.as_str().unwrap();
        assert_eq!(
            owner.search(session, "fictional-phrase").unwrap(),
            json!([])
        );
        assert_eq!(
            owner.search(session, "practice").unwrap(),
            json!([{"id":id,"title":"Practice","kind":"sample_password"}])
        );
        assert!(owner.reveal(session, id).is_none());
        owner.select(session, id).unwrap();
        let detail = owner.reveal(session, id).unwrap();
        assert_eq!(
            detail["fields"],
            json!([{"label":"Password","value":" fictional-phrase "}])
        );
        assert_eq!(detail["note"], "");
        assert_eq!(detail["kind"], "sample_password");
        let item = json!({"session":session,"id":id});
        let revision = owner.edit(edits::Action::Begin, &item).unwrap();
        let update = json!({"session":session,"id":id,"revision":revision["revision"],
                            "title":"Changed","record":request["record"]});
        owner.lock();
        assert!(owner.reveal(session, id).is_none());
        let next = owner.unlock().unwrap();
        let next = next["session"].as_str().unwrap();
        assert!(owner.edit(edits::Action::Update, &update).is_none());
        assert_eq!(owner.search(next, "Practice").unwrap(), json!([]));
        assert!(owner.select(next, id).is_none());
        assert!(create(&mut owner, request, true).is_none());
        let mut body = json!({"session":next,"title":"Boundary","record":{"kind":"sample_password","password":"é".repeat(64)}});
        assert!(create(&mut owner, body.clone(), true).is_some());
        for options in [
            json!({"session":next,"mode":"password","length":64,"digits":true,"symbols":true}),
            json!({"session":next,"mode":"passphrase","words":12}),
        ] {
            body["record"]["password"] = owner.generate_password(&options).unwrap();
            assert!(create(&mut owner, body.clone(), true).is_some());
        }
    }

    #[test]
    fn login_enforces_inert_examples_and_searches_only_titles() {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let opened = owner.unlock().unwrap();
        let session = opened["session"].as_str().unwrap();
        let request = json!({"session":session,"title":"Practice","record":{
            "kind":"sample_login","website":"fictional-site","username":"alias_1.a-b","password":" demo-pass "}});
        assert!(create(&mut owner, request.clone(), false).is_none());
        let long = "x".repeat(33);
        for (key, value) in [
            ("website", ""),
            ("website", "-site"),
            ("website", "site-"),
            ("website", "Upper"),
            ("website", "a.b"),
            ("website", "https://example.invalid"),
            ("website", "user@site"),
            ("website", "site/extra"),
            ("website", "x\n"),
            ("website", &long),
            ("username", ""),
            ("username", "x@y"),
            ("username", " space"),
            ("username", &long),
            ("password", " "),
            ("password", "x\u{0085}"),
            ("password", &"é".repeat(65)),
            ("otp", "forbidden"),
            ("seed", "forbidden"),
            ("kind", "login"),
        ] {
            let mut bad = request.clone();
            bad["record"][key] = json!(value);
            assert!(create(&mut owner, bad, true).is_none());
        }
        let id = create(&mut owner, request, true).unwrap();
        let id = id.as_str().unwrap();
        assert!(id.starts_with("session-record-"));
        for query in ["fictional-site", "alias_1.a-b", "demo-pass"] {
            assert_eq!(owner.search(session, query).unwrap(), json!([]));
        }
        assert_eq!(
            owner.search(session, "practice").unwrap(),
            json!([{"id":id,"title":"Practice","kind":"sample_login"}])
        );
        assert!(owner.reveal(session, id).is_none());
        owner.select(session, id).unwrap();
        let detail = owner.reveal(session, id).unwrap();
        assert_eq!(
            detail["fields"],
            json!([
                {"label":"Website","value":"https://fictional-site.example.invalid"},
                {"label":"Username","value":"alias_1.a-b"},
                {"label":"Password","value":" demo-pass "}
            ])
        );
        let max = json!({"session":session,"title":"Boundary","record":{
            "kind":"sample_login","website":"x".repeat(32),"username":"y".repeat(32),"password":"é".repeat(64)}});
        assert!(create(&mut owner, max, true).is_some());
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

#[cfg(test)]
mod structured_tests;
