//! Test-only replay of Win32 message values. This module installs no observer.
use super::{Command, DemoState, VaultLifecycleEvent};
use deephatch_core::vault_browse::{BrowseCollection, BrowseItem};

// WinUser.h values, also present in the locked windows-sys 0.61.2 bindings.
const WM_WTSSESSION_CHANGE: u32 = 0x02b1;
const WTS_SESSION_LOCK: usize = 0x7;
const WM_POWERBROADCAST: u32 = 0x0218;
const PBT_APMSUSPEND: usize = 0x4;
const PBT_APMRESUMECRITICAL: usize = 0x6;
const PBT_APMRESUMESUSPEND: usize = 0x7;
const PBT_APMRESUMESTANDBY: usize = 0x8;
const PBT_APMRESUMEAUTOMATIC: usize = 0x12;

fn classify(
    current_session: u32,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> Option<VaultLifecycleEvent<'static>> {
    use VaultLifecycleEvent::*;
    match (message, wparam) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK)
            if u32::try_from(lparam as usize) == Ok(current_session) =>
        {
            Some(SessionLock)
        }
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(Suspend),
        (
            WM_POWERBROADCAST,
            PBT_APMRESUMECRITICAL
            | PBT_APMRESUMESUSPEND
            | PBT_APMRESUMESTANDBY
            | PBT_APMRESUMEAUTOMATIC,
        ) => Some(Resume),
        // Never dereference an LPARAM, including a power setting payload.
        _ => None,
    }
}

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
    let state = DemoState::default();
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
    let state = DemoState::default();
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
