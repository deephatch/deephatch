//! Optional native-only Mac window activation and power notifications.
use std::{cell::RefCell, sync::Mutex};

use deephatch_core::vault_service::VaultLifecycleEvent;
#[cfg(feature = "mac-quick-access")]
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use nsworkspace::{Event, Monitor, NotificationListener};
use tauri::{AppHandle, Emitter, Manager};

#[cfg(feature = "mac-quick-access")]
use super::revoke;
use super::{DemoState, LOCK_EVENT, MAIN_WINDOW_LABEL};

thread_local! {
    // Both registrations belong to AppKit's main thread. Tauri already owns
    // its event loop. Never replace its delegate with Monitor::run().
    static OBSERVER: RefCell<Option<Monitor>> = const { RefCell::new(None) };
    #[cfg(feature = "mac-quick-access")]
    static SHORTCUT: RefCell<Option<GlobalHotKeyManager>> = const { RefCell::new(None) };
}

#[cfg(feature = "mac-quick-access")]
fn binding(choice: &str) -> Option<(HotKey, &'static str)> {
    let (modifiers, key, label) = match choice {
        "command-option-k" => (Modifiers::META | Modifiers::ALT, Code::KeyK, "⌘⌥K"),
        "command-shift-space" => (Modifiers::META | Modifiers::SHIFT, Code::Space, "⌘⇧Space"),
        _ => return None,
    };
    Some((HotKey::new(Some(modifiers), key), label))
}

#[cfg(feature = "mac-quick-access")]
fn activate(app: &AppHandle) {
    if !app.state::<DemoState>().session_allowed() {
        return;
    }
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    if !window.is_focused().unwrap_or(false) {
        // A background invocation can only restore a locked window.
        revoke(app, false);
        if window.unminimize().is_err() || window.show().is_err() || window.set_focus().is_err() {
            return;
        }
    }
    let _ = window.emit_to(MAIN_WINDOW_LABEL, "quick-access", ());
}

#[cfg(feature = "mac-quick-access")]
fn register(app: &AppHandle, choice: &str) -> Option<&'static str> {
    let (hotkey, label) = binding(choice)?;
    let manager = GlobalHotKeyManager::new().ok()?;
    manager.register(hotkey).ok()?;
    let handle = app.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state == HotKeyState::Pressed && event.id == hotkey.id() {
            let main = handle.clone();
            let _ = handle.run_on_main_thread(move || activate(&main));
        }
    }));
    SHORTCUT.with(|slot| slot.replace(Some(manager)));
    Some(label)
}

// Never hold this lock while acquiring the owner, scheduling or emitting.
// Multiple notifications can be queued while the main thread is busy.
#[derive(Default)]
struct Admission {
    ready: bool,
    asleep: bool,
    closed: bool,
    pending: usize,
}

#[derive(Default)]
pub(super) struct Gate(Mutex<Admission>);

impl Gate {
    pub(super) fn started(&self) {
        if let Ok(mut gate) = self.0.lock() {
            gate.ready = true;
        }
    }

    pub(super) fn allowed(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|g| g.ready && !g.asleep && !g.closed && g.pending == 0)
    }

    fn begin(&self, asleep: Option<bool>) -> bool {
        let Ok(mut gate) = self.0.lock() else {
            return false;
        };
        if gate.closed {
            return false;
        }
        if let Some(value) = asleep {
            gate.asleep = value;
        }
        gate.pending += 1;
        true
    }

    fn closed(&self) -> bool {
        self.0.lock().map_or(true, |gate| gate.closed)
    }

    fn delivered(&self) {
        if let Ok(mut gate) = self.0.lock() {
            gate.pending -= 1;
        }
    }

    pub(super) fn close(&self, state: &DemoState) -> bool {
        let mut gate = self.0.lock().unwrap_or_else(|err| err.into_inner());
        if gate.closed {
            return false;
        }
        gate.closed = true;
        drop(gate);
        state.process_lifecycle(VaultLifecycleEvent::SessionLock);
        true
    }
}

pub(super) fn process(state: &DemoState, event: Event) -> bool {
    let (signal, asleep) = match event {
        // NSWorkspaceWillPowerOffNotification is a logout or power-off
        // request. Apply the lock policy even if logout is later cancelled.
        Event::DidPowerOff => (VaultLifecycleEvent::SessionLock, None),
        Event::DidSleep => (VaultLifecycleEvent::Suspend, Some(true)),
        Event::DidWake => (VaultLifecycleEvent::Resume, Some(false)),
        Event::DidScreenSleep => {
            return state.process_lifecycle(VaultLifecycleEvent::DisplaySleep)
                && state.power.begin(None);
        }
        _ => return false,
    };
    state.power.begin(asleep) && state.process_lifecycle(signal)
}

fn power_notifications() -> NotificationListener {
    NotificationListener::DidSleep
        | NotificationListener::DidWake
        | NotificationListener::DidScreenSleep
        | NotificationListener::DidPowerOff
}

// An unexpected end, panic or failed main-thread submission permanently
// closes admission. Shutdown marks the gate closed first, so it is benign.
fn supervise(
    state: &DemoState,
    events: impl IntoIterator<Item = Event>,
    mut schedule: impl FnMut() -> bool,
) -> bool {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for event in events {
            if process(state, event) && !schedule() {
                break;
            }
        }
    }));
    state.power.close(state)
}

fn deliver(state: &DemoState, emit: impl FnOnce() -> bool) -> bool {
    // A queued callback can outlive the window. Never emit to a dead
    // renderer or turn ordinary shutdown into a second exit request.
    if state.power.closed() {
        return false;
    }
    if emit() {
        state.power.delivered();
        false
    } else {
        state.power.close(state)
    }
}

pub(super) fn shutdown(app: &AppHandle) {
    let state = app.state::<DemoState>();
    state.power.close(&state);
}

pub(super) fn observe_power(app: &AppHandle) -> std::io::Result<()> {
    let (monitor, events, _stop) = Monitor::new()
        .ok_or_else(|| std::io::Error::other("Mac workspace observer requires the main thread"))?;
    let handle = app.clone();
    std::thread::Builder::new()
        .name("workspace-events".into())
        .spawn(move || {
            let state = handle.state::<DemoState>();
            if supervise(&state, events, || {
                let main = handle.clone();
                handle
                    .run_on_main_thread(move || {
                        let state = main.state::<DemoState>();
                        if deliver(&state, || {
                            main.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ()).is_ok()
                        }) {
                            main.exit(1);
                        }
                    })
                    .is_ok()
            }) {
                // No further observation is possible. Best-effort visual
                // clearing is independent of the permanent native block.
                let _ = handle.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ());
                handle.exit(1);
            }
        })?;
    monitor.subscribe(power_notifications());
    OBSERVER.with(|slot| slot.replace(Some(monitor)));
    app.state::<DemoState>().power.started();
    Ok(())
}

#[cfg(feature = "mac-quick-access")]
pub(super) fn install_shortcut(app: &AppHandle) -> &'static str {
    let choice =
        std::env::var("DEEPHATCH_QUICK_ACCESS").unwrap_or_else(|_| "command-option-k".into());
    let label = if choice == "off" {
        "In app only"
    } else {
        register(app, &choice).unwrap_or("Shortcut unavailable")
    };
    #[cfg(feature = "native-demo-smoke")]
    println!("Mac quick access: {label}");
    label
}

#[cfg(test)]
mod tests {
    use super::super::Command;
    use super::*;

    #[cfg(feature = "mac-quick-access")]
    #[test]
    fn allowlist_disallows_arbitrary_and_unmodified_keys() {
        for setting in [
            "",
            "a",
            "off",
            "cmd+c",
            "media-volume-up",
            "command-option-k;",
        ] {
            assert!(binding(setting).is_none());
        }
        let first = binding("command-option-k").unwrap().0;
        let second = binding("command-shift-space").unwrap().0;
        assert_ne!(first.id(), second.id());
    }

    #[test]
    fn startup_rejects_unlock_until_workspace_registration() {
        let state = DemoState::default();
        assert!(!state.session_allowed());
        assert!(state.owner_for(0, Command::Unlock).is_none());
        assert!(state.owner_for(0, Command::Lock).is_some());
        state.power.started();
        assert!(state.session_allowed());
    }

    #[test]
    fn each_lock_submission_blocks_until_delivered_and_sleep_requires_wake() {
        let state = DemoState::default();
        assert!(process(&state, Event::DidSleep));
        state.power.started();
        assert!(!state.session_allowed());
        assert!(!deliver(&state, || true));
        assert!(!state.session_allowed());
        assert!(!process(&state, Event::DidScreenSleep));
        assert!(process(&state, Event::DidWake));
        assert!(process(&state, Event::DidWake));
        assert!(!deliver(&state, || true));
        assert!(!state.session_allowed());
        assert!(!deliver(&state, || true));
        assert!(state.session_allowed());
        assert!(process(&state, Event::DidPowerOff));
        assert!(!state.session_allowed());
        assert!(!deliver(&state, || true));
        assert!(state.session_allowed());
        assert!(state.owner_for(0, Command::Unlock).is_none());
    }

    #[test]
    fn already_locked_repeated_sleep_and_wake_allow_only_fresh_explicit_unlock() {
        let state = DemoState::ready_for_test();
        for _ in 0..2 {
            let old = state.generation();
            for event in [
                Event::DidSleep,
                Event::DidSleep,
                Event::DidWake,
                Event::DidWake,
            ] {
                assert!(process(&state, event));
            }
            for _ in 0..4 {
                assert!(
                    state
                        .owner_for(state.generation(), Command::Unlock)
                        .is_none()
                );
                assert!(!deliver(&state, || true));
            }
            assert!(state.owner_for(old, Command::Unlock).is_none());
            let mut owner = state
                .owner_for(state.generation(), Command::Unlock)
                .unwrap();
            assert!(owner.session.is_none());
            assert!(owner.unlock().is_some());
            owner.lock();
        }
    }

    #[test]
    fn disconnect_panic_or_failed_scheduling_revoke_and_close_admission() {
        for failure in ["disconnect", "panic", "schedule"] {
            let state = DemoState::ready_for_test();
            let permit = {
                let mut owner = state.owner.lock().unwrap();
                owner.unlock().unwrap();
                owner.vault.permit().unwrap()
            };
            let (tx, rx) = std::sync::mpsc::channel();
            if failure != "disconnect" {
                tx.send(Event::DidWake).unwrap();
                tx.send(Event::DidWake).unwrap();
            }
            drop(tx);
            let mut scheduled = 0;
            let mut revoked_first = false;
            assert!(supervise(&state, rx, || {
                scheduled += 1;
                revoked_first = permit.cancellation().is_cancelled()
                    && state
                        .owner
                        .try_lock()
                        .is_ok_and(|owner| owner.session.is_none());
                if failure == "panic" {
                    panic!("synthetic scheduling panic");
                }
                false
            }));
            assert_eq!(scheduled, usize::from(failure != "disconnect"));
            assert!(scheduled == 0 || revoked_first);
            assert!(permit.cancellation().is_cancelled());
            assert!(state.owner.lock().unwrap().session.is_none());
            state.power.started();
            assert!(!state.session_allowed());
            assert!(!process(&state, Event::DidWake));
            assert!(
                state
                    .owner_for(state.generation(), Command::Unlock)
                    .is_none()
            );
            assert!(state.owner_for(state.generation(), Command::Lock).is_some());
        }
    }

    #[test]
    fn failed_emit_is_terminal_and_shutdown_never_requests_a_second_exit() {
        let state = DemoState::ready_for_test();
        assert!(process(&state, Event::DidWake));
        assert!(process(&state, Event::DidWake));
        assert!(deliver(&state, || false));
        assert!(!deliver(&state, || true));
        assert!(!state.session_allowed());
        assert!(!supervise(&state, [], || unreachable!()));
        let state = DemoState::ready_for_test();
        assert!(process(&state, Event::DidWake));
        assert!(state.power.close(&state));
        assert!(!deliver(&state, || panic!("window already destroyed")));
        assert!(!supervise(&state, [], || unreachable!()));
        assert!(!state.session_allowed());
    }

    #[test]
    fn display_sleep_keeps_access_but_system_power_events_revoke_it() {
        assert!(power_notifications().contains(NotificationListener::DidPowerOff));
        let state = DemoState::default();
        for event in [
            Event::DidSleep,
            Event::DidWake,
            Event::DidWake,
            Event::DidPowerOff,
        ] {
            let before = state.generation();
            let mut owner = state.owner.lock().unwrap();
            let token = owner.unlock().unwrap()["session"]
                .as_str()
                .unwrap()
                .to_owned();
            drop(owner);
            assert!(!process(&state, Event::DidScreenSleep));
            assert_eq!(state.generation(), before);
            assert!(
                state
                    .owner
                    .lock()
                    .unwrap()
                    .search(&token, "shared")
                    .is_some()
            );
            assert!(process(&state, event));
            assert_ne!(state.generation(), before);
            let mut owner = state.owner.lock().unwrap();
            assert!(owner.vault.permit().is_none());
            assert!(owner.search(&token, "shared").is_none());
            assert!(owner.session.is_none());
        }
    }
}
