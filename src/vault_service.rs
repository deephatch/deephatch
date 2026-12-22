//! Native ownership and completion boundary for asynchronous vault work.

use std::time::Instant;

use crate::{
    SessionGate, SessionPermit, UnlockAttempt,
    clipboard_expiry::{
        CleanupOutcome, ClipboardExpiry, ConditionalClear, DEFAULT_EXPIRY, ExpiryTimer,
    },
};

/// Events classified by the trusted native owner. Timers carry the permit from
/// when they were scheduled. The scheduler checks that its deadline is due.
pub enum VaultLifecycleEvent<'a> {
    SessionLock,
    Suspend,
    Resume,
    DisplaySleep,
    Timeout(&'a SessionPermit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultLifecycleOutcome {
    Locked(CleanupOutcome),
    Ignored,
}

struct ActiveSession<S, Index> {
    session: S,
    search_index: Option<Index>,
}

/// Owns the session, its search index and clipboard ownership on a serialized
/// native owner. See `docs/vault-service.md` for worker and platform contracts.
pub struct VaultService<S, Index, ClipboardToken> {
    sessions: SessionGate<ActiveSession<S, Index>>,
    clipboard: ClipboardExpiry<ClipboardToken>,
}

impl<S, Index, ClipboardToken> Default for VaultService<S, Index, ClipboardToken> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S, Index, ClipboardToken> VaultService<S, Index, ClipboardToken> {
    pub const fn new() -> Self {
        Self {
            sessions: SessionGate::new(),
            clipboard: ClipboardExpiry::new(DEFAULT_EXPIRY),
        }
    }

    pub fn begin_unlock(&mut self) -> Option<UnlockAttempt> {
        self.sessions.begin_unlock()
    }

    /// Only the trusted native authenticator may supply an authenticated session.
    #[must_use]
    pub fn finish_unlock(&mut self, attempt: UnlockAttempt, authenticated: Option<S>) -> bool {
        self.sessions.finish_unlock(
            attempt,
            authenticated.map(|session| ActiveSession {
                session,
                search_index: None,
            }),
        )
    }

    /// Obtain a work permit after authorizing the native command's caller.
    pub fn permit(&self) -> Option<SessionPermit> {
        self.sessions.permit()
    }

    /// Synchronously borrow state or prepare inputs for native work. The caller
    /// owns any copies made here and must return with the original permit.
    pub fn with_session<R>(
        &self,
        permit: &SessionPermit,
        use_session: impl FnOnce(&S, Option<&Index>) -> R,
    ) -> Option<R> {
        self.sessions.with_session(permit, |active| {
            use_session(&active.session, active.search_index.as_ref())
        })
    }

    /// Install the index built by sync only while its original permit is current.
    pub fn complete_sync(&mut self, permit: &SessionPermit, index: Index) -> bool {
        let Some(active) = self.sessions.session_mut(permit) else {
            return false;
        };
        active.search_index = Some(index);
        true
    }

    /// Check authorization immediately before a synchronous native effect, such
    /// as delivering a search or item result. Deferred effects must return here
    /// with the original permit at their own publication boundary.
    pub fn publish<R>(&self, permit: &SessionPermit, result: R, publish: impl FnOnce(R)) -> bool {
        self.sessions
            .with_session(permit, |_| publish(result))
            .is_some()
    }

    /// Run a synchronous clipboard write only for the current session. The outer
    /// `None` rejects stale work. A successful write may provide an ownership
    /// token and schedule an expiry. On write failure the previous timer remains.
    pub fn publish_clipboard<R, E>(
        &mut self,
        permit: &SessionPermit,
        now: Instant,
        value: R,
        write: impl FnOnce(R) -> Result<Option<ClipboardToken>, E>,
    ) -> Option<Result<Option<ExpiryTimer>, E>> {
        let clipboard = &mut self.clipboard;
        self.sessions.with_session(permit, |_| {
            write(value).map(|owner| clipboard.record_write(now, owner))
        })
    }

    pub fn on_clipboard_timer(
        &mut self,
        timer: &ExpiryTimer,
        now: Instant,
        backend: &mut impl ConditionalClear<ClipboardToken>,
    ) -> CleanupOutcome {
        self.clipboard.on_timer(timer, now, backend)
    }

    /// Apply a trusted native event on the owner that serializes publication.
    /// Every system resume locks the vault, including delayed and duplicate events.
    /// Display sleep leaves the vault and its independently scheduled timers alone.
    pub fn on_native_event(
        &mut self,
        event: VaultLifecycleEvent<'_>,
        backend: &mut impl ConditionalClear<ClipboardToken>,
    ) -> VaultLifecycleOutcome {
        match event {
            VaultLifecycleEvent::DisplaySleep => VaultLifecycleOutcome::Ignored,
            VaultLifecycleEvent::Timeout(permit)
                if self.with_session(permit, |_, _| ()).is_none() =>
            {
                VaultLifecycleOutcome::Ignored
            }
            VaultLifecycleEvent::SessionLock
            | VaultLifecycleEvent::Suspend
            | VaultLifecycleEvent::Resume
            | VaultLifecycleEvent::Timeout(_) => VaultLifecycleOutcome::Locked(self.lock(backend)),
        }
    }

    /// Invalidate work, drop the owned session and index, and conditionally clear
    /// the clipboard on the same native owner used for publication.
    pub fn lock(&mut self, backend: &mut impl ConditionalClear<ClipboardToken>) -> CleanupOutcome {
        self.sessions.lock();
        self.clipboard.on_lock_or_suspend(backend)
    }

    pub fn suspend(
        &mut self,
        backend: &mut impl ConditionalClear<ClipboardToken>,
    ) -> CleanupOutcome {
        self.lock(backend)
    }
}
