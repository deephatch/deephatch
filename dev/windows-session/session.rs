#![cfg(windows)]
//! No app, IPC, live backend, clipboard or system transition.
use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_service::{VaultLifecycleEvent, VaultLifecycleOutcome, VaultService},
};
use window::{Listener, Stimulus::*};

#[path = "../../src-tauri/src/native_demo/local/win_messages.rs"]
mod messages;
#[allow(unsafe_code)]
mod window;

type Event = VaultLifecycleEvent<'static>;
type Owner = VaultService<(), &'static str, ()>;
struct NoClipboard;
impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        panic!("no clipboard access expected")
    }
}

fn deliver(listener: &Listener, owner: &mut Owner) -> Option<usize> {
    let mut count = 0;
    if listener.drain(|event| {
        assert!(matches!(
            owner.on_native_event(event, &mut NoClipboard),
            VaultLifecycleOutcome::Locked(_)
        ));
        count += 1;
    }) {
        Some(count)
    } else {
        owner.lock(&mut NoClipboard);
        None
    }
}

#[test]
fn session_and_power_revoke_on_a_private_window() {
    // One thread owns the hidden window, queue and synthetic vault. No
    // application work takes place between message dispatch and drain.
    let listener = Listener::open();
    let mut owner = Owner::new();
    for reason in [Lock, Suspend, Automatic, Automatic, Resume] {
        let attempt = owner.begin_unlock().unwrap();
        assert!(owner.finish_unlock(attempt, Some(())));
        let permit = owner.permit().unwrap();
        assert!(owner.complete_sync(&permit, "synthetic"));
        for ignored in [ForeignLock, Status, Unlock] {
            listener.send(ignored);
            assert_eq!(deliver(&listener, &mut owner), Some(0));
            assert_eq!(
                owner.with_session(&permit, |_, index| index.copied()),
                Some(Some("synthetic"))
            );
        }

        listener.send(reason);
        assert_eq!(deliver(&listener, &mut owner), Some(1));
        assert!(permit.cancellation().is_cancelled());
        assert!(!owner.complete_sync(&permit, "late"));
        listener.send(Unlock);
        assert_eq!(deliver(&listener, &mut owner), Some(0));
        assert!(owner.permit().is_none());
    }
    let pending = owner.begin_unlock().unwrap();
    listener.send(Automatic);
    assert_eq!(deliver(&listener, &mut owner), Some(1));
    assert!(!owner.finish_unlock(pending, Some(())));
    listener.close();

    // A second registration with the same class must succeed after cleanup.
    for overflow in [false, true] {
        let listener = Listener::open();
        let attempt = owner.begin_unlock().unwrap();
        assert!(owner.finish_unlock(attempt, Some(())));
        let permit = owner.permit().unwrap();
        if overflow {
            for _ in 0..9 {
                listener.send(Automatic);
            }
        } else {
            listener.send(Close);
        }
        assert_eq!(deliver(&listener, &mut owner), None);
        assert!(permit.cancellation().is_cancelled());
        assert_eq!(deliver(&listener, &mut owner), None);
        listener.close();
    }
}
