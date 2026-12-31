//! Safe boundary to the opt-in fictional Windows executable only.
use super::{DemoState, LOCK_EVENT, MAIN_WINDOW_LABEL};
use deephatch_core::vault_service::VaultLifecycleEvent;
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
};
use tauri::{AppHandle, Emitter, Manager};

type Event = VaultLifecycleEvent<'static>;
pub type Observer = fn(Arc<AtomicBool>, Receiver<()>, &mut dyn FnMut(Event) -> bool);

struct Worker {
    stop: Sender<()>,
    thread: JoinHandle<()>,
    done: Receiver<()>,
}

#[derive(Default)]
pub(super) struct Gate {
    observer: Option<Observer>,
    ready: Arc<AtomicBool>,
    lost: AtomicBool,
    worker: Mutex<Option<Worker>>,
}

impl Gate {
    pub(super) fn new(observer: Observer) -> Self {
        Self {
            observer: Some(observer),
            ..Self::default()
        }
    }

    pub(super) fn allowed(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.lost.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub(super) fn admit_for_test(&self) {
        self.ready.store(true, Ordering::Release);
    }

    fn supervise(&self, state: &DemoState, run: impl FnOnce()) -> bool {
        // An early return and a panic both permanently close admission.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
        self.close(state)
    }

    fn close(&self, state: &DemoState) -> bool {
        if self.lost.swap(true, Ordering::AcqRel) {
            return false;
        }
        state.process_lifecycle(Event::SessionLock);
        true
    }
}

fn clear(app: &AppHandle) -> bool {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if handle.emit_to(MAIN_WINDOW_LABEL, LOCK_EVENT, ()).is_err() {
            let state = handle.state::<DemoState>();
            state.windows.close(&state);
            handle.exit(1);
        }
    })
    .is_ok()
}

pub(super) fn start(app: &AppHandle) -> io::Result<()> {
    let state = app.state::<DemoState>();
    if cfg!(any(
        feature = "native-local-host",
        feature = "sample-import-host",
        feature = "native-demo-smoke",
        feature = "mac-quick-access",
        feature = "gnome-session"
    )) {
        return Err(io::Error::other(
            "Windows listener requires the fictional sample",
        ));
    }
    let observer = state
        .windows
        .observer
        .ok_or_else(|| io::Error::other("Missing Windows observer"))?;
    let mut worker = state
        .windows
        .worker
        .lock()
        .map_err(|_| io::Error::other("Observer unavailable"))?;
    let (stop, rx) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let handle = app.clone();
    let thread = thread::Builder::new().spawn(move || {
        let state = handle.state::<DemoState>();
        if state.windows.supervise(&state, || {
            observer(state.windows.ready.clone(), rx, &mut |event| {
                state.process_lifecycle(event) && clear(&handle)
            });
        }) {
            clear(&handle);
            handle.exit(1);
        }
        drop(state);
        drop(handle);
        let _ = finished.send(());
    })?;
    *worker = Some(Worker { stop, thread, done });
    Ok(())
}

pub(super) fn shutdown(app: &AppHandle) {
    let state = app.state::<DemoState>();
    state.windows.close(&state);
    let worker = state
        .windows
        .worker
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    if let Some(worker) = worker {
        drop(worker.stop);
        // Never wait indefinitely for a worker dispatching into a closing
        // event loop. Join only after it released its Tauri handle.
        if worker
            .done
            .recv_timeout(std::time::Duration::from_secs(2))
            .is_ok()
        {
            let _ = worker.thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_demo::Command;
    #[test]
    fn worker_failure_blocks_even_if_the_last_snapshot_was_healthy() {
        for panic in [false, true] {
            let state = DemoState::default();
            state.windows.admit_for_test();
            let pending = state.owner.lock().unwrap().vault.begin_unlock().unwrap();
            assert!(state.windows.supervise(&state, || {
                if panic {
                    panic!("synthetic worker fault");
                }
            }));
            assert!(pending.cancellation().is_cancelled());
            assert!(!state.session_allowed());
            assert!(!state.windows.close(&state));
        }
    }

    #[test]
    fn loss_is_sticky_and_queued_commands_cannot_cross_revocation() {
        let state = DemoState::default();
        assert!(state.owner_for(0, Command::Unlock).is_none());
        assert!(state.owner_for(0, Command::Lock).is_some());
        for event in [Event::SessionLock, Event::Suspend, Event::Resume] {
            state.windows.ready.store(true, Ordering::Release);
            let before = state.generation();
            let permit = {
                let mut owner = state.owner_for(before, Command::Unlock).unwrap();
                owner.unlock().unwrap();
                owner.vault.permit().unwrap()
            };
            state.windows.ready.store(false, Ordering::Release);
            assert!(state.process_lifecycle(event));
            assert!(permit.cancellation().is_cancelled());
            assert!(state.owner.lock().unwrap().session.is_none());
            state.windows.ready.store(true, Ordering::Release);
            assert!(state.owner_for(before, Command::Search).is_none());
            assert!(state.owner_for(before, Command::Unlock).is_none());
        }
        let pending = state.owner.lock().unwrap().vault.begin_unlock().unwrap();
        assert!(state.windows.close(&state));
        assert!(pending.cancellation().is_cancelled());
        state.windows.ready.store(true, Ordering::Release);
        assert!(
            state
                .owner_for(state.generation(), Command::Unlock)
                .is_none()
        );
    }
}
