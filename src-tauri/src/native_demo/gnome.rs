//! Explicit synthetic GNOME build only. GTK owns the default GLib main context.
use std::cell::RefCell;

use tauri::{AppHandle, Emitter, Manager};

use super::{DemoState, LOCK_EVENT, MAIN_WINDOW_LABEL};

mod logind;
#[cfg(any(test, feature = "gnome-local-session"))]
use super::gnome_gate::Event;
#[cfg(test)]
use super::gnome_gate::Gate;

thread_local! {
    static OBSERVER: RefCell<Vec<gio::SignalSubscription>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn allows(state: &DemoState) -> bool {
    state.gate.as_ref().is_some_and(|gate| !gate.blocked())
}

#[cfg(feature = "gnome-local-session")]
pub(super) fn shutdown(app: &AppHandle) {
    let state = app.state::<DemoState>();
    if let Some(gate) = &state.gate {
        gate.process(&state, Event::Lost);
    }
    OBSERVER.with(|slot| drop(slot.take()));
}

pub(super) fn observe(app: &AppHandle) -> std::io::Result<()> {
    #[cfg(all(feature = "native-local-host", not(feature = "gnome-local-session")))]
    if app.state::<DemoState>().backend.is_some() {
        return Err(std::io::Error::other(
            "GNOME observer requires the offline sample",
        ));
    }
    if app.state::<DemoState>().gate.is_none() {
        return Err(std::io::Error::other("Missing GNOME session gate"));
    }
    let handle = app.clone();
    let subscriptions = logind::subscribe(move |event| {
        let state = handle.state::<DemoState>();
        if state.gate.as_ref().is_some_and(|gate| gate.process(&state, event)) {
            let _ = handle.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ());
        }
    })
    .ok_or_else(|| {
        std::io::Error::other(
            "Cannot confirm an unlocked logind session. Restart the sample in an unlocked GNOME session.",
        )
    })?;
    OBSERVER.with(|slot| slot.replace(subscriptions));
    // Drain normal-priority signals queued during subscription and snapshots
    // before admitting sample commands. Do not clear any observed block.
    let handle = app.clone();
    gio::glib::idle_add_local_once(move || {
        if let Some(gate) = &handle.state::<DemoState>().gate {
            gate.started();
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admission_requires_the_registered_gate_and_idle_barrier() {
        let mut state = DemoState::default();
        assert!(!allows(&state));
        state.gate = Some(Gate::default());
        assert!(!allows(&state));
        let gate = state.gate.as_ref().unwrap();
        assert!(gate.process(&state, Event::Locked(true)));
        gate.started();
        assert!(!allows(&state));
        assert!(!gate.process(&state, Event::Locked(false)));
        assert!(allows(&state));
        assert!(gate.process(&state, Event::Lost));
        gate.started();
        assert!(!allows(&state));
    }

    #[test]
    fn delivered_signals_revoke_the_owner_before_requesting_renderer_clear() {
        let state = DemoState::default();
        let gate = Gate::default();
        gate.started();
        for event in [
            Event::Locked(true),
            Event::Sleep(true),
            Event::Sleep(false),
            Event::Sleep(false),
            Event::Lost,
        ] {
            let generation = state.generation();
            let permit = {
                let mut owner = state.owner.lock().unwrap();
                owner.unlock().unwrap();
                owner.vault.permit().unwrap()
            };
            assert!(gate.process(&state, event));
            assert_ne!(generation, state.generation());
            let owner = state.owner.lock().unwrap();
            assert!(owner.session.is_none());
            assert!(owner.vault.with_session(&permit, |_, _| ()).is_none());
            drop(owner);
            assert!(!gate.process(&state, Event::Locked(false)));
        }
        assert!(gate.blocked());
    }
}
