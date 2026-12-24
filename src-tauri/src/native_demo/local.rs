//! Opt-in native bridge for the separately built loopback client.
//! The default desktop and offline demo have no dependency on the live SDK.
use super::{Command, DENIED, DemoState, is_main_packaged_webview, launch};
use deephatch_core::vault_browse::BrowseCollection;
use serde_json::Value;
use tauri::{
    Manager,
    ipc::{Invoke, InvokeBody},
};

pub type Backend = fn(&str) -> Option<BrowseCollection>;

pub fn run_local(backend: Backend) -> tauri::Result<()> {
    launch(
        DemoState {
            backend: Some(backend),
            ..Default::default()
        },
        tauri::generate_context!("native-live/tauri.conf.json"),
    )
}

fn password(payload: &InvokeBody) -> Option<&str> {
    let InvokeBody::Raw(bytes) = payload else {
        return None;
    };
    if !(1..=1024).contains(&bytes.len()) {
        return None;
    }
    std::str::from_utf8(bytes)
        .ok()
        .filter(|text| !text.contains(['\0', '\r', '\n']))
}

impl DemoState {
    fn reserve_unlock(&self, generation: u64, focused: bool) -> bool {
        let Some(mut owner) = self.owner_for(generation, Command::Unlock) else {
            return false;
        };
        if !focused || !owner.document_ready || owner.session.is_some() || owner.authenticating {
            return false;
        }
        // A canceled worker keeps this one slot until it returns. It cannot
        // publish after a lock, reload, focus loss or resume changes generation.
        owner.authenticating = true;
        true
    }

    fn finish_local(
        &self,
        generation: u64,
        allowed: bool,
        collection: Option<BrowseCollection>,
    ) -> Option<Value> {
        let mut owner = self.owner.lock().ok()?;
        if !std::mem::take(&mut owner.authenticating)
            || !allowed
            || !owner.document_ready
            || generation != self.generation()
            || owner.session.is_some()
        {
            return None;
        }
        self.advance();
        owner.publish_collection(collection?)
    }
}

pub(super) fn begin(invoke: Invoke, backend: Backend, generation: u64, focused: bool) {
    let webview = invoke.message.webview();
    let state = webview.state::<DemoState>();
    if password(invoke.message.payload()).is_none() || !state.reserve_unlock(generation, focused) {
        invoke.resolver.reject(DENIED);
        return;
    }
    let reject = invoke.resolver.clone();
    let result = std::thread::Builder::new()
        .name("synthetic-unlock".into())
        .spawn(move || {
            let Invoke {
                message, resolver, ..
            } = invoke;
            let caller = message.webview();
            // Borrow the raw bytes only for the blocking operation. The renderer
            // never receives SDK errors, wrapped keys, tokens or decrypted rows here.
            let collection = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if caller.state::<DemoState>().generation() != generation {
                    return None;
                }
                password(message.payload()).and_then(backend)
            }))
            .ok()
            .flatten();
            drop(message);
            let reject = resolver.clone();
            let main = caller.clone();
            if caller
                .run_on_main_thread(move || {
                    let allowed = is_main_packaged_webview(&main)
                        && main.window().is_focused().unwrap_or(false);
                    let state = main.state::<DemoState>();
                    if let Some(result) = state.finish_local(generation, allowed, collection) {
                        resolver.resolve(result);
                    } else {
                        resolver.reject(DENIED);
                    }
                })
                .is_err()
            {
                caller
                    .state::<DemoState>()
                    .finish_local(generation, false, None);
                reject.reject(DENIED);
            }
        });
    if result.is_err() {
        state.finish_local(generation, false, None);
        reject.reject(DENIED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deephatch_core::vault_browse::BrowseItem;

    fn collection() -> Option<BrowseCollection> {
        BrowseCollection::try_new(vec![BrowseItem::SecureNote {
            id: "fixture".into(),
            title: "Test".into(),
            notes: "Synthetic".into(),
        }])
        .ok()
    }

    #[test]
    fn raw_input_only_and_no_credentials_in_command_json() {
        for body in [
            InvokeBody::Json(serde_json::json!({})),
            InvokeBody::Json(serde_json::json!({"password": "synthetic"})),
            InvokeBody::Raw(vec![]),
            InvokeBody::Raw(vec![255]),
            InvokeBody::Raw(vec![1; 1025]),
            InvokeBody::Raw(b"a\nb".to_vec()),
        ] {
            assert!(password(&body).is_none());
        }
        assert_eq!(
            password(&InvokeBody::Raw(b"synthetic".to_vec())),
            Some("synthetic")
        );
    }

    #[test]
    fn late_completion_after_revoke_cannot_publish_or_overtake_a_retry() {
        let state = DemoState::default();
        assert!(!state.reserve_unlock(0, true));
        state.owner.lock().unwrap().document_ready = true;
        assert!(!state.reserve_unlock(0, false));
        assert!(state.reserve_unlock(0, true));
        assert!(!state.reserve_unlock(0, true));
        state.advance();
        assert!(!state.reserve_unlock(1, true));
        assert!(state.finish_local(0, true, collection()).is_none());
        assert!(state.owner.lock().unwrap().vault.permit().is_none());
        assert!(state.reserve_unlock(1, true));
        assert!(state.finish_local(1, false, collection()).is_none());
        assert!(state.reserve_unlock(1, true));
        assert!(state.finish_local(1, true, None).is_none());
        assert!(state.owner.lock().unwrap().vault.permit().is_none());
        assert!(state.reserve_unlock(state.generation(), true));
        assert!(
            state
                .finish_local(state.generation(), true, collection())
                .is_some()
        );
        assert!(!state.reserve_unlock(state.generation(), true));
        assert!(state.owner.lock().unwrap().vault.permit().is_some());
    }
}
