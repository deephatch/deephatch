//! Test-only replay of Win32 message values. This module installs no observer.
use super::{Command, DemoState, VaultLifecycleEvent};
use deephatch_core::vault_browse::{BrowseCollection, BrowseItem};

#[path = "win_messages.rs"]
mod messages;
use messages::*;

const CURRENT: u32 = 42;

fn replay(state: &DemoState, message: u32, wparam: usize, lparam: isize) -> bool {
    classify(CURRENT, message, wparam, lparam).is_some_and(|event| state.process_lifecycle(event))
}

fn fixture() -> Option<BrowseCollection> {
    BrowseCollection::try_new(vec![BrowseItem::SecureNote {
        id: "fixture".into(),
        title: "Test".into(),
        notes: "Synthetic".into(),
    }])
    .ok()
}

#[test]
fn message_family_disambiguates_lock_and_resume() {
    use VaultLifecycleEvent::*;
    assert!(matches!(
        classify(CURRENT, 0x02b1, 7, 42),
        Some(SessionLock)
    ));
    assert!(matches!(classify(19, 0x02b1, 7, 19), Some(SessionLock)));
    assert!(classify(19, 0x02b1, 7, 42).is_none());
    assert!(matches!(classify(CURRENT, 0x0218, 4, 0), Some(Suspend)));
    for code in [6, 7, 8, 18] {
        assert!(matches!(classify(CURRENT, 0x0218, code, 0), Some(Resume)));
    }
    #[cfg(target_pointer_width = "64")]
    {
        assert!(classify(CURRENT, 0x02b1, 7, (1 << 32) + 42).is_none());
        assert!(classify(CURRENT, 0x0218, (1 << 32) + 4, 0).is_none());
    }
}

#[test]
fn lock_suspend_and_each_resume_revoke_active_and_pending_authority() {
    let state = DemoState::ready_for_test();
    state.owner.lock().unwrap().document_ready = true;
    for (message, code, parameter) in [
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, 42),
        (WM_POWERBROADCAST, PBT_APMSUSPEND, 0),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC, 0),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC, 0),
        (WM_POWERBROADCAST, PBT_APMRESUMESUSPEND, 0),
        (WM_POWERBROADCAST, PBT_APMRESUMECRITICAL, 0),
        (WM_POWERBROADCAST, PBT_APMRESUMESTANDBY, 0),
    ] {
        let pending = state.generation();
        assert!(state.reserve_unlock(pending, true));
        assert!(replay(&state, message, code, parameter));
        assert!(state.finish_local(pending, true, fixture()).is_none());

        let fresh = state.generation();
        assert!(state.reserve_unlock(fresh, true));
        let (reply, owner) = state.finish_local(fresh, true, fixture()).unwrap();
        let cancel = owner.vault.permit().unwrap().cancellation();
        let active = state.generation();
        drop(owner);
        assert!(replay(&state, message, code, parameter));
        assert!(cancel.is_cancelled());
        assert!(state.owner_for(active, Command::Reveal).is_none());
        assert!(!replay(&state, WM_WTSSESSION_CHANGE, 8, 42)); // OS unlock
        let mut owner = state.owner.lock().unwrap();
        assert!(owner.session.is_none() && owner.vault.permit().is_none());
        assert!(
            owner
                .search(reply["session"].as_str().unwrap(), "")
                .is_none()
        );
    }
}

#[test]
fn foreign_sessions_unlock_and_power_settings_preserve_access() {
    let state = DemoState::ready_for_test();
    state.owner.lock().unwrap().document_ready = true;
    let ignored = [
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, 41),
        (WM_WTSSESSION_CHANGE, 8, 42),
        (WM_POWERBROADCAST, 0x8013, -1), // power setting, opaque payload
        (WM_POWERBROADCAST, 0x000a, 0),  // power status change
        (0, WTS_SESSION_LOCK, 42),
    ];
    assert!(state.reserve_unlock(0, true));
    for (message, code, parameter) in ignored {
        assert!(!replay(&state, message, code, parameter));
    }
    let (reply, owner) = state.finish_local(0, true, fixture()).unwrap();
    let active = state.generation();
    drop(owner);
    for (message, code, parameter) in ignored {
        assert!(!replay(&state, message, code, parameter));
    }
    let mut owner = state.owner_for(active, Command::Search).unwrap();
    assert!(
        owner
            .search(reply["session"].as_str().unwrap(), "")
            .is_some()
    );
}

#[path = "win_admission.rs"]
mod admission;

use admission::{Guard, Source};
use std::cell::Cell;

#[derive(Clone, Copy)]
enum Delivery {
    Healthy,
    Lock,
    Lost,
}

impl Source for Cell<Delivery> {
    fn drain(&self, mut apply: impl FnMut(VaultLifecycleEvent<'static>)) -> bool {
        match self.replace(Delivery::Healthy) {
            Delivery::Healthy => true,
            Delivery::Lost => false,
            Delivery::Lock => {
                apply(VaultLifecycleEvent::SessionLock);
                true
            }
        }
    }
}

fn apply(state: &mut &DemoState, event: VaultLifecycleEvent<'static>) {
    assert!(state.process_lifecycle(event));
}

#[test]
fn listener_loss_permanently_blocks_new_authentication() {
    let state = DemoState::ready_for_test();
    state.owner.lock().unwrap().document_ready = true;
    let source = Cell::new(Delivery::Healthy);
    let mut guard = Guard::new(Some(&source), &state, apply);
    assert_eq!(guard.admit(|s| s.reserve_unlock(0, true)), Some(true));
    source.set(Delivery::Lost);
    assert!(guard.pump().is_none());
    // Already-running workers may still finish outside the admission gate.
    assert!(state.finish_local(0, true, fixture()).is_none());
    // Even a subsequent apparently healthy drain must not permit a new unlock.
    assert!(
        guard
            .admit(|s| s.reserve_unlock(s.generation(), true))
            .is_none()
    );
}

#[test]
fn absent_registration_and_lost_delivery_deny_work_before_publication() {
    let state = DemoState::ready_for_test();
    state.owner.lock().unwrap().document_ready = true;
    let mut missing = Guard::new(None::<&Cell<Delivery>>, &state, apply);
    assert!(
        missing
            .admit(|s| s.reserve_unlock(s.generation(), true))
            .is_none()
    );

    let source = Cell::new(Delivery::Healthy);
    let mut guard = Guard::new(Some(&source), &state, apply);
    for outcome in [Delivery::Lock, Delivery::Lost] {
        let (token, permit, request) = guard
            .admit(|s| {
                let generation = s.generation();
                assert!(s.reserve_unlock(generation, true));
                let (reply, owner) = s.finish_local(generation, true, fixture()).unwrap();
                let permit = owner.vault.permit().unwrap();
                let request = owner.vault.begin_title_search(&permit).unwrap();
                (
                    reply["session"].as_str().unwrap().to_owned(),
                    permit,
                    request,
                )
            })
            .unwrap();
        source.set(outcome);
        assert!(
            guard
                .admit(|_| panic!("work ran during revocation"))
                .is_none()
        );
        assert!(permit.cancellation().is_cancelled());
        let mut owner = state.owner.lock().unwrap();
        assert!(owner.session.is_none() && owner.vault.permit().is_none());
        assert!(owner.search(&token, "Test").is_none());
        assert!(
            owner
                .vault
                .publish_title_search(&request, "Test", 0, |_| panic!("late search"))
                .is_err()
        );
        assert!(!owner.vault.complete_sync(&permit, fixture().unwrap()));
    }
    assert!(
        guard
            .admit(|_| panic!("listener loss was not permanent"))
            .is_none()
    );
}
