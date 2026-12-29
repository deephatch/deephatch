//! Scalar classification shared by the desktop replay and isolated Windows test.
use deephatch_core::vault_service::VaultLifecycleEvent;

// WinUser.h values, also present in the locked windows-sys 0.61.2 bindings.
pub(super) const WM_WTSSESSION_CHANGE: u32 = 0x02b1;
pub(super) const WTS_SESSION_LOCK: usize = 0x7;
pub(super) const WM_POWERBROADCAST: u32 = 0x0218;
pub(super) const PBT_APMSUSPEND: usize = 0x4;
pub(super) const PBT_APMRESUMECRITICAL: usize = 0x6;
pub(super) const PBT_APMRESUMESUSPEND: usize = 0x7;
pub(super) const PBT_APMRESUMESTANDBY: usize = 0x8;
pub(super) const PBT_APMRESUMEAUTOMATIC: usize = 0x12;

pub(super) fn classify(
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
