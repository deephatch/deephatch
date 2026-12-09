//! Native security boundaries for DeepHatch.

pub mod clipboard_expiry;
pub mod kdf_policy;

use std::sync::Arc;

/// One-shot native proof that an authentication attempt was started here.
/// Does not prove authentication succeeded.
pub struct UnlockAttempt(Arc<()>);

/// Opaque native access scoped to one unlock. This is not IPC authorization.
#[derive(Clone)]
pub struct SessionPermit(Arc<()>);

enum State<S> {
    Locked,
    Unlocking(Arc<()>),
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
        let identity = Arc::new(());
        self.state = State::Unlocking(Arc::clone(&identity));
        Some(UnlockAttempt(identity))
    }

    /// Only the trusted native authenticator may supply `Some(session)`.
    /// Pass `None` on authentication failure or cancellation to allow a retry.
    #[must_use]
    pub fn finish_unlock(&mut self, attempt: UnlockAttempt, authenticated: Option<S>) -> bool {
        if !matches!(&self.state, State::Unlocking(current) if Arc::ptr_eq(current, &attempt.0)) {
            return false;
        }
        if let Some(session) = authenticated {
            self.state = State::Unlocked {
                permit: SessionPermit(attempt.0),
                session,
            };
            true
        } else {
            self.state = State::Locked;
            false
        }
    }

    /// Revoke both pending unlocks and issued permits before dropping the
    /// owned session. The caller must separately cancel any detached work.
    pub fn lock(&mut self) {
        drop(std::mem::replace(&mut self.state, State::Locked));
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
            } if Arc::ptr_eq(&active.0, &permit.0) => Some(use_session(session)),
            _ => None,
        }
    }
}
