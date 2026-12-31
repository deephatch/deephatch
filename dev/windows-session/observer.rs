//! Own the hidden registration on one dedicated thread. No renderer commands.
use super::{Event, window::Listener};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, RecvTimeoutError},
};
use std::time::Duration;

#[derive(Default)]
pub(super) struct Power {
    sleeping: bool,
}

impl Power {
    // Drain before and after the status observation. Never use an older
    // status to undo a notification received during that query.
    pub(super) fn tick(
        &mut self,
        listener: &Listener,
        ready: &AtomicBool,
        status: impl FnOnce() -> Option<bool>,
        apply: &mut dyn FnMut(Event) -> bool,
    ) -> bool {
        let mut clean = true;
        let mut healthy = true;
        let mut event = |signal| {
            clean = false;
            match signal {
                Event::Suspend => self.sleeping = true,
                Event::Resume => self.sleeping = false,
                _ => {}
            }
            healthy &= apply(signal);
        };
        if !listener.drain(&mut event) {
            return false;
        }
        let Some(active) = status() else {
            return false;
        };
        if !listener.drain(&mut event) || !healthy {
            return false;
        }
        if !active || listener.locked() || self.sleeping || !clean {
            if ready.swap(false, Ordering::AcqRel) && !apply(Event::SessionLock) {
                return false;
            }
        } else {
            ready.store(true, Ordering::Release);
        }
        true
    }
}

struct Disarm<'a>(&'a AtomicBool);

impl Drop for Disarm<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

pub(super) fn run(
    ready: Arc<AtomicBool>,
    stop: Receiver<()>,
    apply: &mut dyn FnMut(Event) -> bool,
) {
    let listener = Listener::register(ready.clone());
    let disarm = Disarm(&ready);
    let mut power = Power::default();
    while power.tick(&listener, &ready, || listener.interactive(), apply) {
        if !matches!(
            stop.recv_timeout(Duration::from_millis(100)),
            Err(RecvTimeoutError::Timeout)
        ) {
            break;
        }
    }
    drop(disarm);
    listener.close();
}
