//! Command admission shared by the logind observer and the local unlock worker.
use std::sync::atomic::{AtomicU8, Ordering};

use deephatch_core::vault_service::VaultLifecycleEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Locked(bool),
    Sleep(bool),
    Lost,
}

// Independent reasons to deny access. Only a fresh launch can repair a
// broken observer. Unlocking the desktop never reopens a vault.
pub struct Gate(AtomicU8);

const STARTING: u8 = 8;

impl Default for Gate {
    fn default() -> Self {
        Self(AtomicU8::new(STARTING))
    }
}

impl Gate {
    pub fn process(&self, state: &super::DemoState, event: Event) -> bool {
        self.observe(event)
            .is_some_and(|signal| state.process_lifecycle(signal))
    }

    pub fn started(&self) {
        self.0.fetch_and(!STARTING, Ordering::Release);
    }

    pub fn blocked(&self) -> bool {
        self.0.load(Ordering::Acquire) != 0
    }

    pub fn observe(&self, event: Event) -> Option<VaultLifecycleEvent<'static>> {
        const LOCKED: u8 = 1;
        const SLEEPING: u8 = 2;
        const LOST: u8 = 4;
        let (bit, set, signal) = match event {
            Event::Locked(true) => (LOCKED, true, Some(VaultLifecycleEvent::SessionLock)),
            Event::Locked(false) => (LOCKED, false, None),
            Event::Sleep(true) => (SLEEPING, true, Some(VaultLifecycleEvent::Suspend)),
            Event::Sleep(false) => (SLEEPING, false, Some(VaultLifecycleEvent::Resume)),
            Event::Lost => (LOST, true, Some(VaultLifecycleEvent::SessionLock)),
        };
        if set {
            self.0.fetch_or(bit, Ordering::Release);
        } else {
            self.0.fetch_and(!bit, Ordering::Release);
        }
        signal
    }
}
