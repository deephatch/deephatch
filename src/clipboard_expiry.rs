//! Native, content-free policy for ownership-conditioned clipboard cleanup.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

pub const DEFAULT_EXPIRY: Duration = Duration::from_secs(20);

/// Trusted native boundary for a single clipboard. Tokens identify individual
/// writes, not content. The implementation must prove the expected write is
/// still current within the same platform operation or exclusion scope as the
/// clear. A separate check followed by an unconditional clear is not valid.
/// Return `Unavailable` without modifying the clipboard if this cannot be
/// guaranteed. Do not infer ownership from matching contents or privacy hints.
/// The caller must use the same clipboard and token domain for write and cleanup.
pub trait ConditionalClear<Token> {
    fn clear_if_current(&mut self, expected: Token) -> ConditionalClearResult;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionalClearResult {
    Cleared,
    NotCurrent,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupOutcome {
    NoPendingWrite,
    StaleTimer,
    NotDue,
    Attempted(ConditionalClearResult),
}

/// Identifies this particular timer, even when an OS token or deadline repeats.
#[must_use]
pub struct ExpiryTimer {
    identity: Arc<()>,
    deadline: Instant,
}

impl ExpiryTimer {
    pub const fn deadline(&self) -> Instant {
        self.deadline
    }
}

struct PendingWrite<Token> {
    timer: ExpiryTimer,
    owner: Token,
}

/// Holds only the latest write's ownership token, never clipboard contents.
/// Native callers must serialize clipboard writes, timers and lock/suspend
/// transitions per clipboard. This is not a scheduler or an OS event handler.
pub struct ClipboardExpiry<Token> {
    expiry: Duration,
    pending: Option<PendingWrite<Token>>,
}

impl<Token> Default for ClipboardExpiry<Token> {
    fn default() -> Self {
        Self::new(DEFAULT_EXPIRY)
    }
}

impl<Token> ClipboardExpiry<Token> {
    pub const fn new(expiry: Duration) -> Self {
        Self {
            expiry,
            pending: None,
        }
    }

    /// Record a new write using a verified ownership token obtained as part of
    /// that write. `None` disarms cleanup if ownership is uncertain or the
    /// platform cannot provide a conditional clear. Advisory history/preview
    /// hints must not be used to obtain or infer this token.
    pub fn record_write(&mut self, now: Instant, owner: Option<Token>) -> Option<ExpiryTimer> {
        self.pending = None;
        let owner = owner?;
        let deadline = now.checked_add(self.expiry)?;
        let identity = Arc::new(());
        self.pending = Some(PendingWrite {
            timer: ExpiryTimer {
                identity: Arc::clone(&identity),
                deadline,
            },
            owner,
        });
        Some(ExpiryTimer { identity, deadline })
    }

    pub fn on_timer(
        &mut self,
        timer: &ExpiryTimer,
        now: Instant,
        backend: &mut impl ConditionalClear<Token>,
    ) -> CleanupOutcome {
        let Some(write) = &self.pending else {
            return CleanupOutcome::NoPendingWrite;
        };
        if !Arc::ptr_eq(&write.timer.identity, &timer.identity) {
            return CleanupOutcome::StaleTimer;
        }
        if now < write.timer.deadline {
            return CleanupOutcome::NotDue;
        }
        self.cleanup(backend)
    }

    /// Try once immediately on a serialized lock or suspend transition.
    /// The timer is retired even when ownership has changed or the OS cannot
    /// safely perform the operation; there is no unconditional fallback.
    pub fn on_lock_or_suspend(
        &mut self,
        backend: &mut impl ConditionalClear<Token>,
    ) -> CleanupOutcome {
        self.cleanup(backend)
    }

    fn cleanup(&mut self, backend: &mut impl ConditionalClear<Token>) -> CleanupOutcome {
        let Some(write) = self.pending.take() else {
            return CleanupOutcome::NoPendingWrite;
        };
        CleanupOutcome::Attempted(backend.clear_if_current(write.owner))
    }
}
