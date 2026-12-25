//! The optional wrapper supplies only built-in synthetic sources.
use super::*;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportSource {
    OnePassword,
    Bitwarden,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Guide,
    Preview,
    Confirm,
}

/// Fixed codes only. The provider cannot borrow values from decoded records here.
#[derive(Serialize)]
pub struct ImportRow {
    pub ordinal: usize,
    pub kind: &'static str,
    pub mapping: &'static str,
    pub omissions: Vec<&'static str>,
}

#[derive(Serialize)]
pub struct GuideCategory {
    pub label: &'static str,
    pub display: &'static str,
    pub creation: &'static str,
    pub preservation: &'static str,
    pub backend: &'static str,
    pub action: &'static str,
}

#[derive(Serialize)]
pub struct GuideCheck {
    pub label: &'static str,
    pub action: &'static str,
}

#[derive(Serialize)]
pub struct ImportGuide {
    pub categories: Vec<GuideCategory>,
    pub checks: Vec<GuideCheck>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuideRequest<'a> {
    session: &'a str,
}

#[derive(Clone, Copy)]
pub struct ImportBackend {
    pub guide: fn() -> ImportGuide,
    pub preview: fn(ImportSource) -> Option<Vec<ImportRow>>,
    pub note: fn(ImportSource) -> Option<(String, String)>,
}

pub fn run_sample_import(backend: ImportBackend) -> tauri::Result<()> {
    launch(
        DemoState {
            owner: Mutex::new(DemoOwner {
                import_backend: Some(backend),
                ..Default::default()
            }),
            ..Default::default()
        },
        tauri::generate_context!("native-demo/tauri.conf.json"),
    )
}

#[derive(Default)]
pub(super) struct SessionImports {
    pub(super) pending: Option<(ImportSource, String)>,
    imported: [bool; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preview<'a> {
    session: &'a str,
    source: ImportSource,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm<'a> {
    session: &'a str,
    source: ImportSource,
    preview: &'a str,
}

impl DemoOwner {
    pub(super) fn import(&mut self, action: Action, body: &Value) -> Option<Value> {
        let backend = self.import_backend?;
        if !body.is_object() {
            return None;
        }
        match action {
            Action::Guide => {
                let GuideRequest { session } = GuideRequest::deserialize(body).ok()?;
                let active = self.session.as_ref().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                Some(json!((backend.guide)()))
            }
            Action::Preview => {
                let Preview { session, source } = Preview::deserialize(body).ok()?;
                let active = self.session.as_mut().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                active.imports.pending = None;
                let rows = (backend.preview)(source)?;
                let imported = active.imports.imported[source as usize];
                let mut preview = String::new();
                if !imported {
                    let mut nonce = [0_u8; 16];
                    getrandom::fill(&mut nonce).ok()?;
                    preview = format!("{:032x}", u128::from_be_bytes(nonce));
                    active.imports.pending = Some((source, preview.clone()));
                }
                Some(json!({"rows": rows, "imported": imported, "preview": preview}))
            }
            Action::Confirm => {
                let Confirm {
                    session,
                    source,
                    preview,
                } = Confirm::deserialize(body).ok()?;
                let active = self.session.as_mut().filter(|s| s.token == session)?;
                self.vault.with_session(&active.permit, |_, _| ())?;
                let (expected, nonce) = active.imports.pending.as_ref()?;
                if source != *expected
                    || preview != nonce
                    || active.imports.imported[source as usize]
                {
                    return None;
                }
                // Consume authority even if projection or insertion fails.
                // The owner mutex serializes retries with publication and lock.
                active.imports.pending = None;
                let (title, notes) = (backend.note)(source)?;
                let id = self.insert_note(session, &title, &notes)?;
                self.session.as_mut()?.imports.imported[source as usize] = true;
                Some(id)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREVIEW: &str = "demo_import_preview";
    const NOTE: &str = "demo_import_note";

    fn provider() -> ImportBackend {
        ImportBackend {
            guide: || ImportGuide {
                categories: vec![],
                checks: vec![],
            },
            preview: |_| {
                Some(vec![ImportRow {
                    ordinal: 1,
                    kind: "secure_note",
                    mapping: "secure_note",
                    omissions: vec![],
                }])
            },
            note: |_| Some(("Sample note".into(), "Private example".into())),
        }
    }

    fn run(owner: &mut DemoOwner, command: &str, body: Value) -> Option<Value> {
        Command::parse(command)?.run(owner, &InvokeBody::Json(body), true)
    }

    fn opened() -> (DemoOwner, String) {
        let mut owner = DemoOwner {
            document_ready: true,
            import_backend: Some(provider()),
            ..DemoOwner::default()
        };
        let session = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        (owner, session)
    }

    fn preview(owner: &mut DemoOwner, session: &str, source: &str) -> Value {
        let report = run(owner, PREVIEW, json!({"session":session,"source":source})).unwrap();
        assert_eq!(report["imported"], false);
        assert_eq!(report["preview"].as_str().unwrap().len(), 32);
        assert!(!report.to_string().contains("Private example"));
        assert!(!report.to_string().contains("Sample note"));
        json!({"session":session,"source":source,"preview":report["preview"]})
    }

    #[test]
    fn guide_requires_current_session_and_preserves_preview() {
        let (mut owner, session) = opened();
        let confirm = preview(&mut owner, &session, "bitwarden");
        let command = "demo_import_guide";
        let request = json!({"session":session});
        assert!(run(&mut owner, command, json!({"session":"stale"})).is_none());
        assert!(run(&mut owner, command, json!({"session":session,"path":"x"})).is_none());
        assert_eq!(
            run(&mut owner, command, request.clone()),
            Some(json!({"categories":[],"checks":[]}))
        );
        assert!(run(&mut owner, NOTE, confirm).is_some());
        owner.lock();
        assert!(run(&mut owner, command, request).is_none());
    }

    #[test]
    fn only_current_preview_can_add_and_each_source_is_consumed_once() {
        let (mut owner, session) = opened();
        let first = preview(&mut owner, &session, "one_password");
        let second = preview(&mut owner, &session, "bitwarden");
        assert!(run(&mut owner, NOTE, first).is_none());
        for (key, value) in [
            ("session", "stale"),
            ("source", "one_password"),
            ("preview", "wrong"),
            ("title", "override"),
        ] {
            let mut bad = second.clone();
            bad[key] = json!(value);
            assert!(run(&mut owner, NOTE, bad).is_none());
        }
        let id = run(&mut owner, NOTE, second.clone()).unwrap();
        let id = id.as_str().unwrap();
        assert!(id.starts_with("session-note-"));
        assert!(run(&mut owner, NOTE, second).is_none());
        let again = run(
            &mut owner,
            PREVIEW,
            json!({"session":session,"source":"bitwarden"}),
        )
        .unwrap();
        assert_eq!(again["imported"], true);
        assert_eq!(again["preview"], "");
        assert!(
            run(
                &mut owner,
                NOTE,
                json!({"session":session,"source":"bitwarden","preview":""})
            )
            .is_none()
        );
        let rows = owner.search(&session, "Sample note").unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 1);
        assert!(!rows.to_string().contains("Private example"));
        assert!(owner.reveal(&session, id).is_none());
        owner.select(&session, id).unwrap();
        assert_eq!(
            owner.reveal(&session, id).unwrap()["note"],
            "Private example"
        );
        let other = preview(&mut owner, &session, "one_password");
        assert!(run(&mut owner, NOTE, other).is_some());
        assert!(owner.reveal(&session, id).is_none());
        assert_eq!(
            owner
                .search(&session, "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            8
        );
        owner.lock();
        let next = owner.unlock().unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_eq!(
            owner.search(&next, "").unwrap().as_array().unwrap().len(),
            6
        );
        let fresh = preview(&mut owner, &next, "one_password");
        assert!(run(&mut owner, NOTE, fresh).is_some());
    }

    #[test]
    fn editing_and_removing_a_copy_revoke_previews_and_keep_the_source_consumed() {
        let (mut owner, session) = opened();
        let first = preview(&mut owner, &session, "bitwarden");
        let id = run(&mut owner, NOTE, first).unwrap();
        for deleting in [false, true] {
            owner.search(&session, "").unwrap();
            owner.select(&session, id.as_str().unwrap()).unwrap();
            let pending = preview(&mut owner, &session, "one_password");
            let draft = run(
                &mut owner,
                "demo_begin_edit",
                json!({"session":session,"id":id}),
            )
            .unwrap();
            let mut request = json!({"session":session,"id":id,"revision":draft["revision"]});
            if deleting {
                assert_eq!(draft["note"], "Updated");
                request["confirm"] = json!(true);
                assert_eq!(
                    run(&mut owner, "demo_delete_item", request),
                    Some(Value::Null)
                );
            } else {
                request["title"] = json!("Copy");
                request["note"] = json!("Updated");
                assert_eq!(
                    run(&mut owner, "demo_update_item", request),
                    Some(id.clone())
                );
            }
            assert!(run(&mut owner, NOTE, pending).is_none());
            let report = run(
                &mut owner,
                PREVIEW,
                json!({"session":session,"source":"bitwarden"}),
            )
            .unwrap();
            assert_eq!(report["imported"], true);
        }
        assert_eq!(owner.search(&session, "Copy").unwrap(), json!([]));
    }

    #[test]
    fn successful_record_creation_invalidates_an_outstanding_preview() {
        let (mut owner, session) = opened();
        for record in [
            json!({"kind":"card","holder":"Example","digits":"1234","month":"12","year":"2030"}),
            json!({"kind":"identity","first":"Test","last":"Example","alias":"test"}),
        ] {
            let confirm = preview(&mut owner, &session, "bitwarden");
            let create = json!({"session":session,"title":"Sample item","record":record});
            assert!(run(&mut owner, "demo_create_record", create).is_some());
            assert!(run(&mut owner, NOTE, confirm).is_none());
        }
        let fresh = preview(&mut owner, &session, "bitwarden");
        assert!(run(&mut owner, NOTE, fresh).is_some());
    }

    #[test]
    fn no_ambient_access_or_reuse_after_lock_or_collection_change() {
        let (mut owner, session) = opened();
        let request = json!({"session":session,"source":"bitwarden"});
        assert!(run(&mut owner, NOTE, request.clone()).is_none());
        for bad in [
            json!({"session":session,"source":"unknown"}),
            json!({"session":session,"source":"bitwarden","path":"other"}),
            json!([session, "bitwarden"]),
        ] {
            assert!(run(&mut owner, PREVIEW, bad).is_none());
        }
        let body = InvokeBody::Json(request.clone());
        assert!(
            Command::parse(PREVIEW)
                .unwrap()
                .run(&mut owner, &body, false)
                .is_none()
        );
        owner.document_ready = false;
        assert!(run(&mut owner, PREVIEW, request.clone()).is_none());
        owner.document_ready = true;
        let confirm = preview(&mut owner, &session, "bitwarden");
        assert!(
            Command::parse(NOTE)
                .unwrap()
                .run(&mut owner, &InvokeBody::Json(confirm.clone()), false)
                .is_none()
        );
        owner.insert_note(&session, "Example", "Synthetic").unwrap();
        assert!(run(&mut owner, NOTE, confirm).is_none());
        let pending = preview(&mut owner, &session, "bitwarden");
        owner.lock();
        assert!(run(&mut owner, NOTE, pending.clone()).is_none());
        owner.unlock().unwrap();
        assert!(run(&mut owner, NOTE, pending).is_none());
        let new_session = owner.session.as_ref().unwrap().token.clone();
        let preview = preview(&mut owner, &new_session, "bitwarden");
        owner.import_backend = None;
        assert!(run(&mut owner, NOTE, preview.clone()).is_none());
        assert!(
            run(
                &mut owner,
                PREVIEW,
                json!({"session":preview["session"],"source":"bitwarden"})
            )
            .is_none()
        );
    }
}
