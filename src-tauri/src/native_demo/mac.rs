//! Optional native-only Mac window activation and power notifications.
use std::cell::RefCell;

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

pub(super) fn process(state: &DemoState, event: Event) -> bool {
    let signal = match event {
        // NSWorkspaceWillPowerOffNotification is a logout or power-off
        // request. Apply the lock policy even if logout is later cancelled.
        Event::DidPowerOff => VaultLifecycleEvent::SessionLock,
        Event::DidSleep => VaultLifecycleEvent::Suspend,
        Event::DidWake => VaultLifecycleEvent::Resume,
        Event::DidScreenSleep => VaultLifecycleEvent::DisplaySleep,
        _ => return false,
    };
    state.process_lifecycle(signal)
}

fn power_notifications() -> NotificationListener {
    NotificationListener::DidSleep
        | NotificationListener::DidWake
        | NotificationListener::DidScreenSleep
        | NotificationListener::DidPowerOff
}

pub(super) fn observe_power(app: &AppHandle) -> std::io::Result<()> {
    let (monitor, events, _stop) = Monitor::new()
        .ok_or_else(|| std::io::Error::other("Mac workspace observer requires the main thread"))?;
    let handle = app.clone();
    std::thread::Builder::new()
        .name("workspace-events".into())
        .spawn(move || {
            for event in events {
                // Revoke as soon as the channel delivers the signal. Never
                // wait for the UI queue or hold the owner across scheduling.
                if process(&handle.state::<DemoState>(), event) {
                    let main = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        let _ = main.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ());
                    });
                }
            }
        })?;
    monitor.subscribe(power_notifications());
    OBSERVER.with(|slot| slot.replace(Some(monitor)));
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
