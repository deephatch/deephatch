//! Explicit, single-use edits of temporary sample items only.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Begin,
    Cancel,
    Update,
    CopyNote,
    Delete,
}

pub(super) struct Revision {
    id: String,
    nonce: String,
    selection: BrowseSelection,
}

// Reverse only the shapes constructed by the sample composer.
fn draft(detail: BrowseDetail<'_>, expected: &str) -> Option<Value> {
    match detail {
        BrowseDetail::SecureNote { id, title, notes } if id == expected => {
            Some(json!({"kind":"secure_note","title":title,"note":notes}))
        }
        BrowseDetail::Record {
            id,
            title,
            kind,
            fields,
        } if id == expected => {
            let field = |key: &str| {
                fields
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str())
            };
            let record = match kind {
                RecordKind::Structured(schema) => {
                    let values = schema
                        .labels()
                        .iter()
                        .map(|key| field(key))
                        .collect::<Option<Vec<_>>>()?;
                    json!({"kind":schema.wire(),"values":values})
                }
                RecordKind::SamplePassword if fields.len() == 1 => json!({
                    "kind":"sample_password","password":field("password")?
                }),
                RecordKind::SampleLogin if fields.len() == 3 => json!({
                    "kind":"sample_login",
                    "website":field("website")?.strip_prefix("https://")?.strip_suffix(".example.invalid")?,
                    "username":field("username")?,"password":field("password")?
                }),
                RecordKind::Card if fields.len() == 4 => json!({
                    "kind":"card","holder":field("cardholderName")?,
                    "digits":field("number")?.strip_prefix("000000000000")?,
                    "month":field("expMonth")?,"year":field("expYear")?
                }),
                RecordKind::Identity if fields.len() == 3 => json!({
                    "kind":"identity","first":field("firstName")?,"last":field("lastName")?,
                    "alias":field("email")?.strip_suffix("@example.invalid")?
                }),
                _ => return None,
            };
            Some(json!({"kind":record["kind"],"title":title,"record":record}))
        }
        _ => None,
    }
}

fn replacement(body: &Value, id: &str) -> Option<BrowseItem> {
    let title = body.get("title")?.as_str()?;
    if let Some(note) = body.get("note") {
        let note = note.as_str()?;
        return notes::valid_note(title, note).then(|| BrowseItem::SecureNote {
            id: id.to_owned(),
            title: title.trim().to_owned(),
            notes: note.to_owned(),
        });
    }
    let record = records::Draft::parse(body.get("record")?)?;
    records::validated_record(id.to_owned(), title, record)
}

impl DemoOwner {
    pub(super) fn edit(&mut self, action: Action, body: &Value) -> Option<Value> {
        let args = body.as_object()?;
        let token = args.get("session")?.as_str()?;
        let id = args.get("id")?.as_str()?;
        let active = self.session.as_mut().filter(|s| s.token == token)?;
        if active.selected.as_deref() != Some(id) || !active.editable.contains(id) {
            return None;
        }
        let selection = active.visible.get(id)?;
        if matches!(action, Action::Begin) {
            if args.len() != 2 {
                return None;
            }
            active.edit = None;
            let mut output = None;
            self.vault
                .publish_browse_detail(&active.permit, selection, |detail| {
                    output = draft(detail, id)
                })
                .ok()?;
            let mut output = output?;
            let mut nonce = [0u8; 16];
            getrandom::fill(&mut nonce).ok()?;
            let nonce = format!("{:032x}", u128::from_be_bytes(nonce));
            output["revision"] = json!(nonce);
            active.edit = Some(Revision {
                id: id.to_owned(),
                nonce,
                selection: selection.clone(),
            });
            return Some(output);
        }
        let revision = active.edit.as_ref()?;
        if revision.id != id || args.get("revision")?.as_str()? != revision.nonce {
            return None;
        }
        // A matching request consumes the revision even if its input is invalid.
        // Exact key counts below plus required keys exclude mixed and extra payloads.
        let revision = active.edit.take()?;
        let change = match action {
            Action::Cancel if args.len() == 3 => return Some(Value::Null),
            Action::Delete if args.len() == 4 && args.get("confirm")?.as_bool()? => None,
            Action::CopyNote if args.len() == 5 => {
                let title = args.get("title")?.as_str()?;
                let note = args.get("note")?.as_str()?;
                let mut allowed = false;
                self.vault
                    .publish_browse_detail(&active.permit, &revision.selection, |detail| {
                        if let BrowseDetail::SecureNote {
                            id: source,
                            title: original,
                            ..
                        } = detail
                        {
                            allowed =
                                source == id && !original.trim().eq_ignore_ascii_case(title.trim());
                        }
                    })
                    .ok()?;
                if !allowed {
                    return None;
                }
                return self.insert_note(token, title, note);
            }
            Action::Update if args.len() == 5 => Some(replacement(body, id)?),
            _ => return None,
        };
        let next = self.vault.with_session(&active.permit, |_, index| {
            index?.with_selection_change(&revision.selection, id, change)
        })??;
        if !self.vault.complete_sync(&active.permit, next) {
            return None;
        }
        active.invalidate_after_change();
        if matches!(action, Action::Delete) {
            active.editable.remove(id);
            Some(Value::Null)
        } else {
            Some(Value::String(id.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEGIN: &str = "demo_begin_edit";
    const COPY: &str = "demo_copy_note";
    const UPDATE: &str = "demo_update_item";
    const DELETE: &str = "demo_delete_item";
    const CANCEL: &str = "demo_cancel_edit";

    fn run(owner: &mut DemoOwner, command: &str, body: Value) -> Option<Value> {
        Command::parse(command)?.run(owner, &InvokeBody::Json(body), true)
    }

    fn opened() -> (DemoOwner, String) {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let session = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        (owner, session)
    }

    fn selected_note(owner: &mut DemoOwner, session: &str) -> Value {
        let id = owner.insert_note(session, "Before", "Original").unwrap();
        owner.search(session, "").unwrap();
        owner.select(session, id.as_str().unwrap()).unwrap();
        json!({"session":session,"id":id})
    }

    fn revision(owner: &mut DemoOwner, item: &Value) -> Value {
        let mut handle = item.clone();
        handle["revision"] = run(owner, BEGIN, item.clone()).unwrap()["revision"].clone();
        handle
    }

    fn copy_request(owner: &mut DemoOwner, item: &Value) -> Value {
        let mut body = revision(owner, item);
        body["title"] = json!("  Second note  ");
        body["note"] = json!("New body\n東京");
        body
    }

    #[test]
    fn copy_uses_a_fresh_id_preserves_source_and_consumes_the_revision() {
        let (mut owner, session) = opened();
        let item = selected_note(&mut owner, &session);
        let original = item["id"].as_str().unwrap();
        let request = copy_request(&mut owner, &item);
        let result = run(&mut owner, COPY, request.clone()).unwrap();
        let copy = result.as_str().unwrap();
        assert_ne!(copy, original);
        assert!(owner.reveal(&session, original).is_none());
        assert!(owner.reveal(&session, copy).is_none());
        let rows = owner.search(&session, "").unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 8);
        assert!(!rows.to_string().contains("New body"));
        owner.select(&session, original).unwrap();
        assert!(run(&mut owner, COPY, request.clone()).is_none());
        assert!(run(&mut owner, UPDATE, request).is_none());
        let source = run(&mut owner, BEGIN, item).unwrap();
        assert_eq!(source["title"], "Before");
        assert_eq!(source["note"], "Original");
        owner.select(&session, copy).unwrap();
        let saved = run(&mut owner, BEGIN, json!({"session":session,"id":copy})).unwrap();
        assert_eq!(saved["title"], "Second note");
        assert_eq!(saved["note"], "New body\n東京");
        owner.lock();
        let fresh = owner.unlock().unwrap();
        assert_eq!(
            owner
                .search(fresh["session"].as_str().unwrap(), "Second note")
                .unwrap(),
            json!([])
        );
    }

    #[test]
    fn copy_rejects_same_titles_bad_payloads_stale_selection_and_full_collection() {
        let (mut owner, session) = opened();
        let item = selected_note(&mut owner, &session);
        let id = item["id"].as_str().unwrap();
        for (field, value) in [
            ("title", "Before"),
            ("title", "  bEfOrE  "),
            ("note", " "),
            ("extra", "unused"),
        ] {
            let request = copy_request(&mut owner, &item);
            let mut bad = request.clone();
            bad[field] = json!(value);
            assert!(run(&mut owner, COPY, bad).is_none());
            assert!(run(&mut owner, COPY, request).is_none());
        }
        let stale = copy_request(&mut owner, &item);
        owner.search(&session, "").unwrap();
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, COPY, stale).is_none());
        for _ in 0..18 {
            owner.insert_note(&session, "Filler", "Synthetic").unwrap();
        }
        owner.search(&session, "").unwrap();
        owner.select(&session, id).unwrap();
        let full = copy_request(&mut owner, &item);
        assert!(run(&mut owner, COPY, full.clone()).is_none());
        assert!(run(&mut owner, UPDATE, full).is_none());
        assert_eq!(owner.reveal(&session, id).unwrap()["note"], "Original");
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            25
        );
    }

    #[test]
    fn built_in_login_cannot_be_edited_or_deleted_even_with_a_temporary_revision() {
        let (mut owner, session) = opened();
        let temporary = selected_note(&mut owner, &session);
        let mut forged = revision(&mut owner, &temporary);
        let id = "synthetic-login";
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, BEGIN, json!({"session":session,"id":id})).is_none());
        forged["id"] = json!(id);
        let mut update = forged.clone();
        update["title"] = json!("Changed");
        update["note"] = json!("Replacement");
        assert!(run(&mut owner, UPDATE, update).is_none());
        forged["confirm"] = json!(true);
        assert!(run(&mut owner, DELETE, forged).is_none());
        assert_eq!(owner.reveal(&session, id).unwrap()["kind"], "sample_login");
        assert_eq!(owner.search(&session, "sample login").unwrap()[0]["id"], id);
    }

    #[test]
    fn notes_refresh_search_and_require_explicit_removal() {
        let (mut owner, session) = opened();
        let item = selected_note(&mut owner, &session);
        let id = item["id"].as_str().unwrap();
        let mut update = revision(&mut owner, &item);
        update["title"] = json!("After");
        update["note"] = json!("Private body");
        assert_eq!(run(&mut owner, UPDATE, update.clone()).unwrap(), id);
        assert!(owner.reveal(&session, id).is_none());
        assert_eq!(owner.search(&session, "Before").unwrap(), json!([]));
        let rows = owner.search(&session, "after").unwrap();
        assert_eq!(
            rows,
            json!([{"id":id,"title":"After","kind":"secure_note"}])
        );
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, UPDATE, update).is_none());
        assert_eq!(owner.reveal(&session, id).unwrap()["note"], "Private body");
        for flag in [json!(false), json!("true"), Value::Null] {
            let mut remove = revision(&mut owner, &item);
            remove["confirm"] = flag;
            assert!(run(&mut owner, DELETE, remove.clone()).is_none());
            remove["confirm"] = json!(true);
            assert!(run(&mut owner, DELETE, remove).is_none());
        }
        let mut remove = revision(&mut owner, &item);
        remove["confirm"] = json!(true);
        assert_eq!(run(&mut owner, DELETE, remove.clone()), Some(Value::Null));
        assert!(run(&mut owner, DELETE, remove).is_none());
        assert_eq!(owner.search(&session, "after").unwrap(), json!([]));
        assert!(owner.select(&session, id).is_none());
    }

    #[test]
    fn records_round_trip_and_cannot_change_type() {
        let (mut owner, session) = opened();
        let card =
            json!({"kind":"card","holder":"Tester","digits":"0123","month":"01","year":"2028"});
        let identity = json!({"kind":"identity","first":"Test","last":"Person","alias":"sample"});
        let login = json!({"kind":"sample_login","website":"portal","username":"test.name","password":" demo-pass "});
        let password = json!({"kind":"sample_password","password":" demo-pass "});
        for (record, other, key, value) in [
            (&password, &login, "password", " changed "),
            (&login, &password, "website", "new-site"),
            (&login, &card, "website", "new-portal"),
            (&identity, &login, "alias", "edited"),
            (&card, &identity, "digits", "0007"),
            (&identity, &card, "alias", "changed"),
        ] {
            let id = owner
                .create_record(&json!({"session":session,"title":"Test","record":record}))
                .unwrap();
            let item = json!({"session":session,"id":id});
            owner.search(&session, "").unwrap();
            owner.select(&session, id.as_str().unwrap()).unwrap();
            let unsupported = copy_request(&mut owner, &item);
            assert!(run(&mut owner, COPY, unsupported).is_none());
            let draft = run(&mut owner, BEGIN, item.clone()).unwrap();
            assert_eq!(&draft["record"], record);
            assert_eq!(draft["kind"], record["kind"]);
            let mut update = json!({"session":session,"id":id,"revision":draft["revision"],"title":"New","record":other});
            assert!(run(&mut owner, UPDATE, update.clone()).is_none());
            update["record"] = record.clone();
            update["record"][key] = json!(if key == "password" { " " } else { "!" });
            update["revision"] = revision(&mut owner, &item)["revision"].clone();
            assert!(run(&mut owner, UPDATE, update.clone()).is_none());
            update["record"][key] = json!(value);
            update["revision"] = revision(&mut owner, &item)["revision"].clone();
            assert_eq!(run(&mut owner, UPDATE, update.clone()), Some(id.clone()));
            owner.search(&session, "New").unwrap();
            owner.select(&session, id.as_str().unwrap()).unwrap();
            assert_eq!(
                run(&mut owner, BEGIN, item).unwrap()["record"],
                update["record"]
            );
        }
    }

    #[test]
    fn temporary_login_edits_remain_selection_bound_and_removal_needs_confirmation() {
        check_credential_edit(
            json!({"kind":"sample_login","website":"a","username":"test","password":"initial"}),
            2,
        );
    }

    #[test]
    fn standalone_password_edits_remain_selection_bound_and_removal_needs_confirmation() {
        check_credential_edit(json!({"kind":"sample_password","password":"initial"}), 0);
    }

    fn check_credential_edit(record: Value, index: usize) {
        let (mut owner, session) = opened();
        let id = run(
            &mut owner,
            "demo_create_record",
            json!({"session":session,"title":"Practice","record":record}),
        )
        .unwrap();
        let item = json!({"session":session,"id":id});
        let id = id.as_str().unwrap();
        owner.search(&session, "").unwrap();
        owner.select(&session, id).unwrap();
        let mut update = revision(&mut owner, &item);
        update["title"] = json!("Changed");
        update["record"] = record;
        update["record"]["password"] = json!(" amended ");
        owner.search(&session, "Practice").unwrap();
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, UPDATE, update.clone()).is_none());
        update["revision"] = revision(&mut owner, &item)["revision"].clone();
        assert_eq!(run(&mut owner, UPDATE, update.clone()).unwrap(), id);
        assert!(owner.reveal(&session, id).is_none());
        owner.search(&session, "Changed").unwrap();
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, UPDATE, update).is_none());
        assert_eq!(
            owner.reveal(&session, id).unwrap()["fields"][index]["value"],
            " amended "
        );
        let mut remove = revision(&mut owner, &item);
        remove["confirm"] = json!(false);
        assert!(run(&mut owner, DELETE, remove.clone()).is_none());
        remove["confirm"] = json!(true);
        assert!(run(&mut owner, DELETE, remove.clone()).is_none());
        remove["revision"] = revision(&mut owner, &item)["revision"].clone();
        assert_eq!(run(&mut owner, DELETE, remove), Some(Value::Null));
        assert_eq!(owner.search(&session, "Changed").unwrap(), json!([]));
        assert!(owner.select(&session, id).is_none());
    }

    #[test]
    fn malformed_requests_cancellation_and_stale_handles_fail_closed() {
        let (mut owner, session) = opened();
        let item = selected_note(&mut owner, &session);
        let id = item["id"].as_str().unwrap();
        let remove = |owner: &mut DemoOwner| {
            let mut handle = revision(owner, &item);
            handle["confirm"] = json!(true);
            handle
        };
        assert!(
            Command::parse(BEGIN)
                .unwrap()
                .run(&mut owner, &InvokeBody::Json(item.clone()), false)
                .is_none()
        );
        let mut invalid = revision(&mut owner, &item);
        invalid["title"] = json!("New");
        invalid["note"] = json!(" ");
        assert!(run(&mut owner, UPDATE, invalid.clone()).is_none());
        invalid["note"] = json!("Retry");
        assert!(run(&mut owner, UPDATE, invalid).is_none());
        let old = remove(&mut owner);
        let mut cancel = revision(&mut owner, &item);
        assert!(run(&mut owner, DELETE, old).is_none());
        assert_eq!(run(&mut owner, CANCEL, cancel.clone()), Some(Value::Null));
        cancel["confirm"] = json!(true);
        assert!(run(&mut owner, DELETE, cancel).is_none());
        let stale = remove(&mut owner);
        owner.select(&session, "synthetic-card").unwrap();
        assert!(
            run(
                &mut owner,
                BEGIN,
                json!({"session":session,"id":"synthetic-card"})
            )
            .is_none()
        );
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, DELETE, stale).is_none());
        let stale = remove(&mut owner);
        owner.search(&session, "").unwrap();
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, DELETE, stale).is_none());
        let stale = remove(&mut owner);
        owner.insert_note(&session, "Other", "Body").unwrap();
        owner.search(&session, "").unwrap();
        owner.select(&session, id).unwrap();
        assert!(run(&mut owner, DELETE, stale).is_none());
        assert_eq!(owner.reveal(&session, id).unwrap()["note"], "Original");
        let stale = remove(&mut owner);
        owner.lock();
        assert!(run(&mut owner, DELETE, stale.clone()).is_none());
        let fresh = owner.unlock().unwrap();
        assert!(run(&mut owner, DELETE, stale).is_none());
        assert_eq!(
            owner
                .search(fresh["session"].as_str().unwrap(), "Before")
                .unwrap(),
            json!([])
        );
    }

    #[test]
    fn stale_generation_and_lookalike_ids_never_authorize_edits() {
        let state = DemoState::default();
        let generation = state.generation();
        state.advance();
        for name in [BEGIN, CANCEL, UPDATE, COPY, DELETE] {
            assert!(
                state
                    .owner_for(generation, Command::parse(name).unwrap())
                    .is_none()
            );
        }
        let id = "session-note-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let collection = BrowseCollection::try_new(vec![BrowseItem::SecureNote {
            id: id.into(),
            title: "Built in".into(),
            notes: "Body".into(),
        }])
        .unwrap();
        let opened = owner.publish_collection(collection).unwrap();
        let session = opened["session"].as_str().unwrap();
        owner.search(session, "").unwrap();
        owner.select(session, id).unwrap();
        assert!(run(&mut owner, BEGIN, json!({"session":session,"id":id})).is_none());
    }
}
