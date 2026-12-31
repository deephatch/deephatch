#![cfg(windows)]
//! No app, IPC, live backend, clipboard or system transition.
use admission::{Guard, Source};
use deephatch_core::{
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_service::{VaultLifecycleEvent, VaultLifecycleOutcome, VaultService},
};
use window::{Listener, Stimulus::*};

#[path = "../../src-tauri/src/native_demo/local/win_admission.rs"]
mod admission;

#[path = "../../src-tauri/src/native_demo/local/win_messages.rs"]
mod messages;
mod observer;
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

impl Source for Listener {
    fn drain(&self, apply: impl FnMut(Event)) -> bool {
        Listener::drain(self, apply)
    }
}

fn guard(listener: &Listener) -> Guard<'_, Listener, Owner> {
    Guard::new(Some(listener), Owner::new(), |owner, event| {
        assert!(matches!(
            owner.on_native_event(event, &mut NoClipboard),
            VaultLifecycleOutcome::Locked(_)
        ));
    })
}

fn unlock(owner: &mut Owner) -> deephatch_core::SessionPermit {
    let attempt = owner.begin_unlock().unwrap();
    assert!(owner.finish_unlock(attempt, Some(())));
    let permit = owner.permit().unwrap();
    assert!(owner.complete_sync(&permit, "synthetic"));
    permit
}

#[test]
fn session_and_power_revoke_on_a_private_window() {
    // One thread owns the hidden window, queue and synthetic vault. No
    // application work takes place between message dispatch and drain.
    let listener = Listener::open();
    let mut gate = guard(&listener);
    for reason in [Lock, Suspend, Automatic, Automatic, Resume] {
        let permit = gate.admit(unlock).unwrap();
        for ignored in [ForeignLock, Status, Unlock] {
            listener.send(ignored);
            assert_eq!(gate.pump(), Some(0));
            assert_eq!(
                gate.admit(|owner| owner.with_session(&permit, |_, index| index.copied()))
                    .unwrap(),
                Some(Some("synthetic"))
            );
        }

        listener.send(reason);
        assert_eq!(gate.pump(), Some(1));
        assert!(permit.cancellation().is_cancelled());
        assert_eq!(
            gate.admit(|owner| owner.complete_sync(&permit, "late")),
            Some(false)
        );
        listener.send(Unlock);
        assert_eq!(gate.pump(), Some(0));
        assert_eq!(gate.admit(|owner| owner.permit().is_none()), Some(true));
    }
    let pending = gate.admit(|owner| owner.begin_unlock().unwrap()).unwrap();
    listener.send(Automatic);
    assert_eq!(gate.pump(), Some(1));
    assert_eq!(
        gate.admit(|owner| owner.finish_unlock(pending, Some(()))),
        Some(false)
    );
    let pending = gate.admit(|owner| owner.begin_unlock().unwrap()).unwrap();
    let cancellation = pending.cancellation();
    listener.send(Close);
    assert!(
        gate.admit(|owner| owner.finish_unlock(pending, Some(())))
            .is_none()
    );
    assert!(cancellation.is_cancelled());
    assert!(gate.admit(unlock).is_none());
    listener.close();

    // A second registration with the same class must succeed after cleanup.
    for overflow in [false, true] {
        let listener = Listener::open();
        let mut gate = guard(&listener);
        let permit = gate.admit(unlock).unwrap();
        if overflow {
            for _ in 0..9 {
                listener.send(Automatic);
            }
        } else {
            listener.send(Close);
        }
        assert!(
            gate.admit(|owner| owner.complete_sync(&permit, "late"))
                .is_none()
        );
        assert!(permit.cancellation().is_cancelled());
        listener.send(Unlock);
        assert!(gate.admit(unlock).is_none());
        assert_eq!(gate.pump(), None);
        listener.close();
    }

    // Exercise the same hidden listener and barrier as the opt-in host.
    // No requirement that a hosted service session be interactive.
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let ready = Arc::new(AtomicBool::new(false));
    let listener = Listener::register(ready.clone());
    let mut power = observer::Power::default();
    let mut received = vec![];
    let mut apply = |event| {
        received.push(event);
        true
    };
    assert!(power.tick(&listener, &ready, || Some(false), &mut apply));
    assert!(!ready.load(Ordering::Acquire));
    assert!(power.tick(
        &listener,
        &ready,
        || {
            listener.send(Lock);
            Some(true)
        },
        &mut apply
    ));
    assert!(!ready.load(Ordering::Acquire));
    for (signal, expected) in [
        (Status, false),
        (Unlock, true),
        (Suspend, false),
        (Status, false),
        (Resume, false),
        (Status, true),
    ] {
        listener.send(signal);
        assert!(power.tick(&listener, &ready, || Some(true), &mut apply));
        assert_eq!(ready.load(Ordering::Acquire), expected);
    }
    assert!(power.tick(&listener, &ready, || Some(false), &mut apply));
    assert!(!ready.load(Ordering::Acquire));
    assert!(matches!(
        received.as_slice(),
        [
            Event::SessionLock,
            Event::Suspend,
            Event::Resume,
            Event::SessionLock
        ]
    ));
    assert!(!power.tick(&listener, &ready, || None, &mut |_| true));
    listener.close();
    let listener = Listener::register(ready.clone());
    assert!(power.tick(&listener, &ready, || Some(true), &mut |_| true));
    assert!(ready.load(Ordering::Acquire));
    listener.send(Disconnect);
    assert!(!power.tick(&listener, &ready, || Some(true), &mut |_| true));
    assert!(!ready.load(Ordering::Acquire));
    listener.send(Unlock);
    assert!(!power.tick(&listener, &ready, || Some(true), &mut |_| true));
    listener.close();
    let (tx, rx) = std::sync::mpsc::channel();
    drop(tx);
    observer::run(ready.clone(), rx, &mut |_| true);
    assert!(!ready.load(Ordering::Acquire));
    Listener::open().close();
}
