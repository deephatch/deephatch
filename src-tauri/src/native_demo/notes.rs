//! Offline sample only. New notes live in the current native snapshot.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteArgs<'a> {
    session: &'a str,
    title: &'a str,
    note: &'a str,
}

impl DemoOwner {
    pub(super) fn create_note(&mut self, body: &Value) -> Option<Value> {
        let args = NoteArgs::deserialize(body).ok()?;
        self.insert_note(args.session, args.title, args.note)
    }

    pub(super) fn insert_note(&mut self, session: &str, title: &str, note: &str) -> Option<Value> {
        let active = self.session.as_mut().filter(|s| s.token == session)?;
        if title.len() > 128
            || title.trim().is_empty()
            || title.chars().any(char::is_control)
            || note.len() > 8192
            || note.trim().is_empty()
            || note
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return None;
        }
        let mut nonce = [0_u8; 16];
        getrandom::fill(&mut nonce).ok()?;
        let id = format!("session-note-{:032x}", u128::from_be_bytes(nonce));
        let next = self.vault.with_session(&active.permit, |_, index| {
            index?.with_added_note(id.clone(), title.trim().to_owned(), note.to_owned(), 25)
        })??;
        if !self.vault.complete_sync(&active.permit, next) {
            return None;
        }
        #[cfg(feature = "sample-import-host")]
        {
            active.imports.pending = None;
        }
        active.visible.clear();
        active.selected = None;
        Some(Value::String(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create(owner: &mut DemoOwner, body: Value, focused: bool) -> Option<Value> {
        Command::parse("demo_create_note")?.run(owner, &InvokeBody::Json(body), focused)
    }

    #[test]
    fn new_notes_use_existing_search_and_selection_and_disappear_on_lock() {
        let mut owner = DemoOwner {
            document_ready: true,
            ..DemoOwner::default()
        };
        let session = owner.unlock().unwrap()["session"].clone();
        let token = session.as_str().unwrap();
        let body = json!({"session":session,"title":"  Shared title  ","note":"Synthetic\nbody"});
        let old = owner.search(token, "shared").unwrap()[0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        owner.select(token, &old).unwrap();
        let id = create(&mut owner, body.clone(), true)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        assert!(owner.reveal(token, &old).is_none());
        assert!(owner.select(token, &id).is_none());
        let rows = owner.search(token, "SHARED").unwrap();
        assert_eq!(rows.as_array().unwrap().len(), 3);
        assert!(!rows.to_string().contains("body"));
        assert!(owner.reveal(token, &id).is_none());
        owner.select(token, &id).unwrap();
        assert_eq!(owner.reveal(token, &id).unwrap()["note"], "Synthetic\nbody");
        owner.lock();
        assert!(owner.reveal(token, &id).is_none());
        assert!(create(&mut owner, body.clone(), true).is_none());
        let next = owner.unlock().unwrap()["session"].clone();
        assert!(create(&mut owner, body, true).is_none());
        assert_eq!(
            owner
                .search(next.as_str().unwrap(), "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            5
        );
        assert!(owner.select(next.as_str().unwrap(), &id).is_none());
    }

    #[test]
    fn native_validation_rejects_invalid_requests_and_caps_the_session() {
        let mut owner = DemoOwner::default();
        let session = owner.unlock().unwrap()["session"].clone();
        let body = json!({"session":session,"title":"é".repeat(64),"note":"🦀".repeat(2048)});
        assert!(create(&mut owner, body.clone(), true).is_none());
        owner.document_ready = true;
        assert!(create(&mut owner, body.clone(), false).is_none());
        for (key, value) in [
            ("session", "stale"),
            ("title", "  "),
            ("title", "a\nb"),
            ("note", "  "),
            ("note", "a\0"),
            ("id", "custom"),
            ("title", &"é".repeat(65)),
            ("note", &"🦀".repeat(2049)),
        ] {
            let mut invalid = body.clone();
            invalid[key] = json!(value);
            assert!(create(&mut owner, invalid, true).is_none());
        }
        for _ in 0..20 {
            assert!(create(&mut owner, body.clone(), true).is_some());
        }
        assert!(create(&mut owner, body, true).is_none());
        assert_eq!(
            owner
                .search(session.as_str().unwrap(), "")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            25
        );
    }
}
