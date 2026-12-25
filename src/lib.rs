//! Native security boundaries for DeepHatch.

pub mod clipboard_expiry;
pub mod kdf_policy;
pub mod matched_pair;
pub mod note_editor;
pub mod vault_browse;
pub mod vault_service;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A read-only cooperative cancellation signal for native work.
#[derive(Clone)]
pub struct CancellationSignal(Arc<AtomicBool>);

impl CancellationSignal {
    fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Work may stop when cancelled. Publication still requires a current permit.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn same_operation(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// One-shot native proof that an authentication attempt was started here.
/// Does not prove authentication succeeded.
pub struct UnlockAttempt(CancellationSignal);

impl UnlockAttempt {
    pub fn cancellation(&self) -> CancellationSignal {
        self.0.clone()
    }
}

/// Opaque native access scoped to one unlock. This is not IPC authorization.
#[derive(Clone)]
pub struct SessionPermit(CancellationSignal);

impl SessionPermit {
    pub fn cancellation(&self) -> CancellationSignal {
        self.0.clone()
    }
}

enum State<S> {
    Locked,
    Unlocking(CancellationSignal),
    Unlocked { permit: SessionPermit, session: S },
}

/// Owns the active session; the native caller must serialize transitions.
/// Authentication and window authorization belong outside the gate.
pub struct SessionGate<S> {
    state: State<S>,
}

impl<S> Default for SessionGate<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S> Drop for SessionGate<S> {
    fn drop(&mut self) {
        self.lock();
    }
}

impl<S> SessionGate<S> {
    pub const fn new() -> Self {
        Self {
            state: State::Locked,
        }
    }

    /// Starts a single in-flight attempt. No work is authorized yet.
    pub fn begin_unlock(&mut self) -> Option<UnlockAttempt> {
        if !matches!(self.state, State::Locked) {
            return None;
        }
        let operation = CancellationSignal::new();
        self.state = State::Unlocking(operation.clone());
        Some(UnlockAttempt(operation))
    }

    /// Only the trusted native authenticator may supply `Some(session)`.
    /// Pass `None` on authentication failure or cancellation to allow a retry.
    #[must_use]
    pub fn finish_unlock(&mut self, attempt: UnlockAttempt, authenticated: Option<S>) -> bool {
        if !matches!(&self.state, State::Unlocking(current) if current.same_operation(&attempt.0)) {
            return false;
        }
        attempt.0.cancel();
        if let Some(session) = authenticated {
            self.state = State::Unlocked {
                permit: SessionPermit(CancellationSignal::new()),
                session,
            };
            true
        } else {
            self.state = State::Locked;
            false
        }
    }

    /// Revoke authorization and signal cancellation before dropping the
    /// owned session. Detached work must cooperate and recheck at publication.
    pub fn lock(&mut self) {
        match std::mem::replace(&mut self.state, State::Locked) {
            State::Unlocking(operation) => operation.cancel(),
            State::Unlocked { permit, .. } => permit.0.cancel(),
            State::Locked => {}
        }
    }

    /// Obtain a permit only after authorizing the native command's caller.
    pub fn permit(&self) -> Option<SessionPermit> {
        match &self.state {
            State::Unlocked { permit, .. } => Some(permit.clone()),
            State::Locked | State::Unlocking(_) => None,
        }
    }

    /// Recheck the permit at the point of synchronous, native use. Do not
    /// start detached work, block on I/O, or pass secrets to JavaScript here.
    pub fn with_session<R>(
        &self,
        permit: &SessionPermit,
        use_session: impl FnOnce(&S) -> R,
    ) -> Option<R> {
        match &self.state {
            State::Unlocked {
                permit: active,
                session,
            } if active.0.same_operation(&permit.0) => Some(use_session(session)),
            _ => None,
        }
    }

    fn session_mut(&mut self, permit: &SessionPermit) -> Option<&mut S> {
        match &mut self.state {
            State::Unlocked {
                permit: active,
                session,
            } if active.0.same_operation(&permit.0) => Some(session),
            _ => None,
        }
    }
}
