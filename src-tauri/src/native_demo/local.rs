//! Opt-in native bridge for the separately built loopback client.
//! The default desktop and offline demo have no dependency on the live SDK.
use super::{
    Command, DENIED, DemoState, LOCK_EVENT, MAIN_WINDOW_LABEL, NoClipboard,
    is_main_packaged_webview, launch,
};
use deephatch_core::vault_browse::BrowseCollection;
use deephatch_core::vault_service::VaultLifecycleEvent;
use serde_json::Value;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tauri::{
    Manager,
    ipc::{Invoke, InvokeBody},
};

const AUTH_LIMIT: Duration = Duration::from_secs(30);
pub(super) const IDLE: Duration = if cfg!(feature = "native-demo-smoke") {
    Duration::from_secs(4)
} else {
    Duration::from_secs(300)
};

/// This is an app activation check, never a claim that the OS session is unlocked.
pub(super) fn active_application() -> bool {
    #[cfg(target_os = "macos")]
    {
        let Some(main) = objc2::MainThreadMarker::new() else {
            return false;
        };
        let app = objc2_app_kit::NSApplication::sharedApplication(main);
        app.isActive() && !app.isHidden()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

impl DemoState {
    fn revoke_if_due(&self, now: Instant, foreground: bool) -> bool {
        let Ok(mut owner) = self.owner.lock() else {
            return true;
        };
        if let Some(session) = &owner.session {
            if foreground && now.saturating_duration_since(session.activity) < IDLE {
                return false;
            }
            // Deadline and permit come from the same session under the owner lock.
            let permit = session.permit.clone();
            if foreground {
                owner
                    .vault
                    .on_native_event(VaultLifecycleEvent::Timeout(&permit), &mut NoClipboard);
                owner.session = None;
            } else {
                owner.lock();
            }
        } else if let Some((generation, started)) = owner.authenticating {
            if self.generation() != generation
                || (foreground && now.saturating_duration_since(started) < AUTH_LIMIT)
            {
                return false;
            }
            // Keep the worker slot occupied until it actually returns.
            owner.lock();
        } else {
            return false;
        }
        self.advance();
        true
    }
}

pub(super) fn enforce(app: &AppHandle, foreground: bool) {
    if app
        .state::<DemoState>()
        .revoke_if_due(Instant::now(), foreground)
    {
        let reason = if foreground { "timeout" } else { "inactive" };
        let _ = app.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, reason);
    }
}

pub(super) fn start_guard(app: &AppHandle) -> std::io::Result<()> {
    let handle = app.clone();
    std::thread::Builder::new()
        .name("local-vault-idle".into())
        .spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                let main = handle.clone();
                // One outstanding tick at most, even when AppKit has paused dispatch.
                let (tx, rx) = mpsc::channel();
                if handle
                    .run_on_main_thread(move || {
                        let Some(window) = main.get_webview_window(MAIN_WINDOW_LABEL) else {
                            return;
                        };
                        enforce(
                            &main,
                            active_application() && window.is_focused().unwrap_or(false),
                        );
                        let _ = tx.send(());
                    })
                    .is_err()
                {
                    break;
                }
                loop {
                    match rx.recv_timeout(Duration::from_millis(500)) {
                        Ok(()) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                        // Enforce the deadline independently of the UI event loop.
                        // AppKit foreground checks stay on the main thread.
                        Err(RecvTimeoutError::Timeout) => enforce(&handle, true),
                    }
                }
            }
        })?;
    Ok(())
}

pub type Backend = fn(&str) -> Option<BrowseCollection>;

pub fn run_local(backend: Backend) -> tauri::Result<()> {
    if cfg!(all(
        feature = "gnome-local-session",
        not(target_os = "linux")
    )) {
        return Err(std::io::Error::other("GNOME local session requires Linux").into());
    }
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
        if !focused
            || !owner.document_ready
            || owner.session.is_some()
            || owner.authenticating.is_some()
        {
            return false;
        }
        // A canceled worker keeps this one slot until it returns. It cannot
        // publish after a lock, reload, focus loss or resume changes generation.
        owner.authenticating = Some((generation, Instant::now()));
        true
    }

    fn finish_local(
        &self,
        generation: u64,
        allowed: bool,
        collection: Option<BrowseCollection>,
    ) -> Option<(Value, std::sync::MutexGuard<'_, super::DemoOwner>)> {
        let mut owner = self.owner.lock().ok()?;
        let (attempt, started) = owner.authenticating?;
        if generation != attempt {
            return None;
        }
        owner.authenticating = None;
        if started.elapsed() >= AUTH_LIMIT
            || !allowed
            || !self.session_allowed()
            || !owner.document_ready
            || generation != self.generation()
            || owner.session.is_some()
        {
            return None;
        }
        self.advance();
        // Keep publication serialized with worker-thread revocation through
        // the synchronous reply, just like every other vault command.
        let result = owner.publish_collection(collection?)?;
        // A workspace event may have blocked admission while waiting for
        // this owner to finish building the index.
        #[cfg(target_os = "macos")]
        if !self.session_allowed() {
            owner.lock();
            self.advance();
            return None;
        }
        Some((result, owner))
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
                let state = caller.state::<DemoState>();
                if !state.session_allowed() || state.generation() != generation {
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
                        && main.window().is_focused().unwrap_or(false)
                        && active_application();
                    enforce(main.app_handle(), allowed);
                    let state = main.state::<DemoState>();
                    if let Some((result, owner)) =
                        state.finish_local(generation, allowed, collection)
                    {
                        resolver.resolve(result);
                        drop(owner);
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
mod windows;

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

    #[cfg(feature = "gnome-local-session")]
    #[test]
    fn opted_in_backend_without_a_gate_cannot_admit_commands() {
        let state = DemoState {
            backend: Some(|_| None),
            ..DemoState::ready_for_test()
        };
        state.owner.lock().unwrap().document_ready = true;
        assert!(!state.reserve_unlock(state.generation(), true));
        assert!(state.owner_for(state.generation(), Command::Lock).is_some());
    }

    #[test]
    fn gnome_startup_and_lost_observer_block_local_authentication() {
        use crate::native_demo::gnome_gate::{Event, Gate};
        let state = DemoState {
            gate: Some(Gate::default()),
            ..DemoState::ready_for_test()
        };
        state.owner.lock().unwrap().document_ready = true;
        let gate = state.gate.as_ref().unwrap();
        let generation = state.generation();
        assert!(!state.reserve_unlock(generation, true));
        gate.observe(Event::Locked(true));
        gate.started();
        assert!(!state.reserve_unlock(generation, true));
        gate.observe(Event::Locked(false));
        assert!(state.reserve_unlock(generation, true));
        // Refuse publication even before generation revocation runs.
        gate.observe(Event::Lost);
        assert!(state.finish_local(generation, true, collection()).is_none());
        gate.started();
        gate.observe(Event::Locked(false));
        gate.observe(Event::Sleep(false));
        assert!(!state.reserve_unlock(generation, true));
        assert!(state.owner_for(generation, Command::Lock).is_some());
    }

    #[test]
    fn gnome_events_invalidate_pending_workers_and_active_permits() {
        use crate::native_demo::gnome_gate::{Event, Gate};
        for event in [
            Event::Locked(true),
            Event::Sleep(true),
            Event::Sleep(false),
            Event::Lost,
        ] {
            let state = DemoState {
                gate: Some(Gate::default()),
                ..DemoState::ready_for_test()
            };
            let gate = state.gate.as_ref().unwrap();
            state.owner.lock().unwrap().document_ready = true;
            gate.started();
            let pending = state.generation();
            assert!(state.reserve_unlock(pending, true));
            assert!(gate.process(&state, event));
            assert!(!state.reserve_unlock(state.generation(), true));
            assert!(state.finish_local(pending, true, collection()).is_none());
            assert!(!state.reserve_unlock(pending, true));
            if event == Event::Lost {
                gate.started();
                assert!(!state.reserve_unlock(state.generation(), true));
                continue;
            }
            if event == Event::Sleep(true) {
                assert!(!gate.process(&state, Event::Locked(false)));
                assert!(!state.reserve_unlock(state.generation(), true));
                assert!(gate.process(&state, Event::Sleep(false)));
            }
            assert!(!gate.process(&state, Event::Locked(false)));
            let fresh = state.generation();
            assert!(state.reserve_unlock(fresh, true));
            let (_, owner) = state.finish_local(fresh, true, collection()).unwrap();
            let cancel = owner.vault.permit().unwrap().cancellation();
            drop(owner);
            let active = state.generation();
            assert!(gate.process(&state, event));
            assert!(cancel.is_cancelled());
            assert!(state.owner_for(active, Command::Reveal).is_none());
            assert!(gate.process(&state, Event::Lost));
            assert!(!state.reserve_unlock(state.generation(), true));
        }
    }

    fn locking_events() -> [VaultLifecycleEvent<'static>; 4] {
        use VaultLifecycleEvent::*;
        [SessionLock, Suspend, Resume, Resume]
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn workspace_loss_blocks_pending_and_future_local_authentication() {
        let state = DemoState::default();
        state.owner.lock().unwrap().document_ready = true;
        let pending = state.generation();
        assert!(!state.reserve_unlock(pending, true));
        state.power.started();
        assert!(state.reserve_unlock(pending, true));
        assert!(state.power.close(&state));
        assert!(state.finish_local(pending, true, collection()).is_none());
        assert!(!state.reserve_unlock(state.generation(), true));
        assert!(state.owner.lock().unwrap().vault.permit().is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn workspace_logout_request_blocks_pending_local_publication() {
        let state = DemoState::ready_for_test();
        state.owner.lock().unwrap().document_ready = true;
        let pending = state.generation();
        assert!(state.reserve_unlock(pending, true));
        assert!(crate::native_demo::mac::process(
            &state,
            nsworkspace::Event::DidPowerOff
        ));
        assert!(!state.reserve_unlock(state.generation(), true));
        assert!(state.finish_local(pending, true, collection()).is_none());
        assert!(state.owner.lock().unwrap().vault.permit().is_none());
    }

    #[test]
    fn native_worker_revokes_inflight_unlock_before_renderer_delivery() {
        let state = DemoState::ready_for_test();
        state.owner.lock().unwrap().document_ready = true;
        for event in locking_events() {
            let pending = state.generation();
            assert!(state.reserve_unlock(pending, true));
            assert!(!state.process_lifecycle(VaultLifecycleEvent::DisplaySleep));
            assert_eq!(state.generation(), pending);
            // No application loop or renderer is running during this test.
            std::thread::scope(|scope| {
                assert!(
                    scope
                        .spawn(|| state.process_lifecycle(event))
                        .join()
                        .unwrap()
                );
            });
            assert_ne!(state.generation(), pending);
            assert!(!state.reserve_unlock(state.generation(), true));
            assert!(state.finish_local(pending, true, collection()).is_none());
            assert!(state.owner.lock().unwrap().vault.permit().is_none());
        }
    }

    #[test]
    fn reply_and_native_revocation_serialize_and_stale_work_cannot_reenter() {
        let state = DemoState::ready_for_test();
        state.owner.lock().unwrap().document_ready = true;
        for event in locking_events() {
            let pending = state.generation();
            assert!(state.reserve_unlock(pending, true));
            assert!(!state.process_lifecycle(VaultLifecycleEvent::DisplaySleep));
            let (reply, guard) = state.finish_local(pending, true, collection()).unwrap();
            let before = state.generation();
            assert!(state.owner.try_lock().is_err());
            let token = reply["session"].as_str().unwrap();
            let cancellation = guard.vault.permit().unwrap().cancellation();
            std::thread::scope(|scope| {
                let worker = scope.spawn(|| state.process_lifecycle(event));
                drop(guard);
                assert!(worker.join().unwrap());
            });
            assert!(cancellation.is_cancelled());
            assert!(state.owner_for(before, Command::Reveal).is_none());
            let mut owner = state.owner.lock().unwrap();
            assert!(owner.session.is_none() && owner.vault.permit().is_none());
            assert!(owner.search(token, "").is_none());
            drop(owner);
            let fresh = state.generation();
            assert!(state.reserve_unlock(fresh, true));
            let (_, mut owner) = state.finish_local(fresh, true, collection()).unwrap();
            assert!(owner.search(token, "").is_none());
            drop(owner);
            assert!(state.owner_for(before, Command::Reveal).is_none());
            assert!(state.process_lifecycle(VaultLifecycleEvent::Resume));
        }
    }

    #[test]
    fn display_sleep_alone_preserves_active_access_and_idle_deadline() {
        let state = DemoState::ready_for_test();
        state.owner.lock().unwrap().document_ready = true;
        assert!(state.reserve_unlock(0, true));
        let (reply, guard) = state.finish_local(0, true, collection()).unwrap();
        let before = state.generation();
        let activity = guard.session.as_ref().unwrap().activity;
        drop(guard);
        assert!(!state.process_lifecycle(VaultLifecycleEvent::DisplaySleep));
        let mut owner = state.owner_for(before, Command::Search).unwrap();
        assert_eq!(owner.session.as_ref().unwrap().activity, activity);
        assert!(
            owner
                .search(reply["session"].as_str().unwrap(), "")
                .is_some()
        );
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
    fn expired_session_cannot_be_renewed_and_a_new_unlock_gets_its_own_deadline() {
        let state = DemoState::ready_for_test();
        let mut owner = state.owner.lock().unwrap();
        owner.document_ready = true;
        let token = owner.publish_collection(collection().unwrap()).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_owned();
        let deadline = owner.session.as_ref().unwrap().activity + IDLE;
        drop(owner);
        assert!(!state.revoke_if_due(deadline - Duration::from_millis(1), true));
        assert!(state.revoke_if_due(deadline, true));
        let mut owner = state.owner.lock().unwrap();
        assert!(owner.vault.permit().is_none());
        assert!(owner.search(&token, "").is_none());
        owner.publish_collection(collection().unwrap()).unwrap();
        owner.session.as_mut().unwrap().activity = deadline;
        drop(owner);
        assert!(!state.revoke_if_due(deadline, true));
        assert!(state.revoke_if_due(Instant::now(), false));
        assert!(!state.revoke_if_due(Instant::now(), false));
    }

    #[test]
    fn deadline_or_inactivity_during_authentication_revokes_worker_authority() {
        for foreground in [true, false] {
            let state = DemoState::ready_for_test();
            state.owner.lock().unwrap().document_ready = true;
            assert!(state.reserve_unlock(0, true));
            let started = state.owner.lock().unwrap().authenticating.unwrap().1;
            assert!(!state.revoke_if_due(started, true));
            let now = if foreground {
                started + AUTH_LIMIT
            } else {
                started
            };
            assert!(state.revoke_if_due(now, foreground));
            assert!(!state.reserve_unlock(1, true));
            assert!(!state.revoke_if_due(now, foreground));
            assert!(state.finish_local(0, true, collection()).is_none());
            assert!(state.owner.lock().unwrap().vault.permit().is_none());
            assert!(state.reserve_unlock(1, true));
        }
    }

    #[test]
    fn late_completion_after_revoke_cannot_publish_or_overtake_a_retry() {
        let state = DemoState::ready_for_test();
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
