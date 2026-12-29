//! Explicit synthetic GNOME build only. GTK owns the default GLib main context.
use std::cell::RefCell;

use tauri::{AppHandle, Emitter, Manager};

use super::{DemoState, LOCK_EVENT, MAIN_WINDOW_LABEL};

mod logind;
use logind::{Event, Gate};

thread_local! {
    static OBSERVER: RefCell<Vec<gio::SignalSubscription>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn allows(app: &AppHandle) -> bool {
    app.try_state::<Gate>().is_some_and(|gate| !gate.blocked())
}

fn process(state: &DemoState, gate: &Gate, event: Event) -> bool {
    gate.observe(event)
        .is_some_and(|signal| state.process_lifecycle(signal))
}

pub(super) fn observe(app: &AppHandle) -> std::io::Result<()> {
    #[cfg(feature = "native-local-host")]
    if app.state::<DemoState>().backend.is_some() {
        return Err(std::io::Error::other(
            "GNOME observer requires the offline sample",
        ));
    }
    if !app.manage(Gate::default()) {
        return Err(std::io::Error::other("GNOME observer already installed"));
    }
    let handle = app.clone();
    let subscriptions = logind::subscribe(move |event| {
        if process(&handle.state::<DemoState>(), &handle.state::<Gate>(), event) {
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
    gio::glib::idle_add_local_once(move || handle.state::<Gate>().started());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
            assert!(process(&state, &gate, event));
            assert_ne!(generation, state.generation());
            let owner = state.owner.lock().unwrap();
            assert!(owner.session.is_none());
            assert!(owner.vault.with_session(&permit, |_, _| ()).is_none());
            drop(owner);
            assert!(!process(&state, &gate, Event::Locked(false)));
        }
        assert!(gate.blocked());
    }
}
