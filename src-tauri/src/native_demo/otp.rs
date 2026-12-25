//! Optional sample Login display. The SDK remains in the separate wrapper.
use super::*;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Provider = fn() -> Option<(String, u64)>;

pub fn run_sample_otp(backend: imports::ImportBackend, provider: Provider) -> tauri::Result<()> {
    launch(
        DemoState {
            owner: Mutex::new(DemoOwner {
                import_backend: Some(backend),
                otp_backend: Some(provider),
                ..Default::default()
            }),
            ..Default::default()
        },
        tauri::generate_context!("native-demo/tauri.conf.json"),
    )
}

const PERIOD_MS: u64 = 30_000;

fn now_ms() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis()
        .try_into()
        .ok()
}

fn response(code: String, expires_at_ms: u64, now: u64) -> Option<Value> {
    if code.len() != 6
        || !code.bytes().all(|b| b.is_ascii_digit())
        || !expires_at_ms.is_multiple_of(PERIOD_MS)
        || !(1..=PERIOD_MS).contains(&expires_at_ms.checked_sub(now)?)
    {
        return None;
    }
    Some(json!({"code":code,"expires_at_ms":expires_at_ms}))
}

impl DemoOwner {
    pub(super) fn totp(&self, body: &Value) -> Option<Value> {
        self.totp_checked(body, now_ms)
    }

    fn totp_checked(&self, body: &Value, clock: fn() -> Option<u64>) -> Option<Value> {
        let provider = self.otp_backend?;
        if !body.is_object() {
            return None;
        }
        let args = ItemArgs::deserialize(body).ok()?;
        let active = self.session.as_ref().filter(|s| s.token == args.session)?;
        if args.id != "synthetic-login" || active.selected.as_deref() != Some(args.id.as_str()) {
            return None;
        }
        let selection = active.visible.get(&args.id)?;
        let mut result = None;
        self.vault
            .publish_browse_detail(&active.permit, selection, |item| {
                if matches!(
                    item,
                    BrowseDetail::Record {
                        id: "synthetic-login",
                        kind: RecordKind::SampleLogin,
                        ..
                    }
                ) {
                    result = provider().and_then(|(code, expiry)| response(code, expiry, clock()?));
                }
            })
            .ok()?;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(owner: &mut DemoOwner, body: Value, focused: bool) -> Option<Value> {
        Command::parse("demo_totp")?.run(owner, &InvokeBody::Json(body), focused)
    }

    fn unavailable() -> Option<(String, u64)> {
        panic!("unauthorized adapter invocation")
    }

    #[test]
    fn only_six_digits_in_the_current_period_are_returned() {
        for (code, expiry, now) in [
            ("12345", 60_000, 59_999),
            ("12345x", 60_000, 59_999),
            ("1234567", 60_000, 59_999),
            ("123456", 59_999, 59_990),
            ("123456", 60_000, 60_000),
            ("123456", 60_000, 60_001),
            ("123456", 90_000, 59_999),
        ] {
            assert!(response(code.into(), expiry, now).is_none());
        }
        assert_eq!(
            response("012345".into(), 60_000, 30_000),
            Some(json!({"code":"012345","expires_at_ms":60000}))
        );
    }

    #[test]
    fn temporary_login_with_matching_title_cannot_call_the_otp_provider() {
        let mut owner = DemoOwner {
            document_ready: true,
            otp_backend: Some(unavailable),
            ..Default::default()
        };
        let session = owner.unlock().unwrap()["session"].clone();
        let token = session.as_str().unwrap();
        for record in [
            json!({"kind":"sample_login","website":"library","username":"river.reader","password":"fictional-owl-42"}),
            json!({"kind":"sample_password","password":"fictional-owl-42"}),
        ] {
            let id = owner
                .create_record(&json!({"session":token,"title":"Sample login","record":record}))
                .unwrap();
            owner.search(token, "Sample login").unwrap();
            owner.select(token, id.as_str().unwrap()).unwrap();
            for target in [id, json!("synthetic-login")] {
                assert!(request(&mut owner, json!({"session":token,"id":target}), true).is_none());
            }
        }
    }

    #[test]
    fn require_focused_ready_document_and_current_selected_login() {
        let mut owner = DemoOwner {
            otp_backend: Some(unavailable),
            ..Default::default()
        };
        let opened = owner.unlock().unwrap();
        let token = opened["session"].as_str().unwrap();
        let login = "synthetic-login";
        let body = json!({"session":token,"id":login});
        let rows = owner.search(token, "").unwrap();
        assert!(
            rows.as_array()
                .unwrap()
                .iter()
                .all(|row| row.as_object().unwrap().len() == 3)
        );
        assert!(request(&mut owner, body.clone(), true).is_none());
        owner.select(token, login).unwrap();
        assert!(request(&mut owner, body.clone(), true).is_none());
        owner.document_ready = true;
        assert!(request(&mut owner, body.clone(), false).is_none());
        for malformed in [
            json!([token, login]),
            json!({"session":"stale","id":login}),
            json!({"session":token,"id":login,"time":0}),
            json!({"session":token,"id":login,"seed":"forbidden"}),
        ] {
            assert!(request(&mut owner, malformed, true).is_none());
        }
        owner.select(token, "synthetic-card").unwrap();
        assert!(request(&mut owner, body.clone(), true).is_none());
        assert!(
            request(
                &mut owner,
                json!({"session":token,"id":"synthetic-card"}),
                true
            )
            .is_none()
        );
        owner.select(token, login).unwrap();
        owner.otp_backend = None;
        assert!(request(&mut owner, body.clone(), true).is_none());
        owner.otp_backend = Some(|| None);
        assert!(request(&mut owner, body.clone(), true).is_none());
        owner.otp_backend = Some(|| Some(("012345".into(), 60_000)));
        let result = owner.totp_checked(&body, || Some(59_999)).unwrap();
        assert_eq!(result.as_object().unwrap().len(), 2);
        assert_eq!(result["code"], "012345");
        assert!(result["expires_at_ms"].is_u64());
        owner.otp_backend = Some(unavailable);
        owner.search(token, "login").unwrap();
        assert!(request(&mut owner, body.clone(), true).is_none());
        owner.select(token, login).unwrap();
        owner.lock();
        assert!(request(&mut owner, body.clone(), true).is_none());
        let next = owner.unlock().unwrap();
        let new_token = next["session"].as_str().unwrap();
        owner.search(new_token, "").unwrap();
        owner.select(new_token, login).unwrap();
        assert!(request(&mut owner, body, true).is_none());
    }

    #[test]
    fn matching_id_on_a_different_kind_or_snapshot_is_insufficient() {
        let mut owner = DemoOwner {
            document_ready: true,
            otp_backend: Some(unavailable),
            ..Default::default()
        };
        let id = "synthetic-login";
        let collection = || {
            BrowseCollection::try_new(vec![BrowseItem::SecureNote {
                id: id.into(),
                title: "Example".into(),
                notes: "Test".into(),
            }])
            .unwrap()
        };
        let opened = owner.publish_collection(collection()).unwrap();
        let token = opened["session"].as_str().unwrap();
        let body = json!({"session":token,"id":id});
        owner.search(token, "").unwrap();
        owner.select(token, id).unwrap();
        assert!(request(&mut owner, body.clone(), true).is_none());
        assert!(
            owner
                .vault
                .complete_sync(&owner.session.as_ref().unwrap().permit, collection())
        );
        assert!(request(&mut owner, body, true).is_none());
    }
}
