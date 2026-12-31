//! Serialized, offline synthetic draft model. No transport or write authority.
//! Keep one owner across unlocks. Call revoke on every lock, selection or
//! context change. A trusted driver supplies current selections and fresh
//! observations. Never accept those assertions from a renderer.

#[cfg(unix)]
mod journal;

use crate::{
    SessionPermit,
    matched_pair::{self, Assessment, Evidence, Operation, Pair},
    vault_browse::is_valid_item_id,
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub session: &'a SessionPermit,
    /// Nonzero, never reused for another selection, account or pair context.
    pub generation: u64,
    pub id: &'a str,
}

#[derive(Clone, Copy)]
pub struct Snapshot<'a> {
    pub id: &'a str,
    pub revision: &'a str,
    pub body: &'a str,
    pub personal_secure_note: bool,
}

fn valid_text(text: &str) -> bool {
    text.len() <= 4096
        && !text.trim().is_empty()
        && !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
}

impl Snapshot<'_> {
    fn matches(self, s: Selection<'_>) -> bool {
        !s.session.0.is_cancelled()
            && s.generation != 0
            && self.id == s.id
            && is_valid_item_id(self.id)
            && self.personal_secure_note
            && is_valid_item_id(self.revision)
            && valid_text(self.body)
    }
}

/// Native, single-use completion handles. Opaque allocation identity binds
/// callbacks to one attempt even across editor instances and unlocks.
pub struct Attempt(Arc<()>);
pub struct Readback {
    attempt: Attempt,
    revision: String,
}
pub struct Case(Arc<()>);

/// Trusted driver attestation after independent resolution of this case.
/// A timeout, absence or matching text alone cannot establish either outcome.
pub enum Resolution {
    ConfirmedNoCommit,
    CommitReconciled,
}

pub struct Dispatch<'a> {
    pub id: &'a str,
    pub expected_revision: &'a str,
    pub body: &'a str,
    pub attempt: Attempt,
}

// Distinct from Selection::generation. A fresh observation is required even
// for the same selection after reconciliation, revocation or editor replacement.
fn next_observation() -> Option<u64> {
    static LAST: Mutex<u64> = Mutex::new(0);
    let mut last = LAST.lock().ok()?;
    *last = last.checked_add(1)?;
    Some(*last)
}

enum Qualification {
    Absent,
    Awaiting { approved: Pair, generation: u64 },
    SyntheticPersonalEdit,
}

enum Phase {
    Editing,
    Sent,
    Checking,
    Conflict,
}

struct Draft {
    session: SessionPermit,
    generation: u64,
    id: String,
    revision: String,
    original: String,
    changed: Option<String>,
    phase: Phase,
    qualification: Qualification,
}

/// One active note at most. Only the opaque pending marker survives revocation.
/// Default is memory-only. Unix restart tests must use initialize once and
/// reopen thereafter, with no fallback after errors.
#[derive(Default)]
pub struct Editor {
    #[cfg(unix)]
    journal: Option<journal::Journal>,
    active: Option<Draft>,
    pending: Option<Arc<()>>,
}

impl Editor {
    // Always install the in-memory block before touching disk. Only a
    // successful terminal transition may remove it.
    fn transition(&mut self, pending: bool) -> bool {
        #[cfg(unix)]
        if let Some(journal) = &mut self.journal
            && journal.transition(pending).is_err()
        {
            self.revoke();
            return false;
        }
        if !pending {
            self.pending = None;
        }
        true
    }

    pub fn revoke(&mut self) {
        self.active = None;
    }

    fn current(&mut self, s: Selection<'_>) -> Option<&mut Draft> {
        let d = self.active.as_ref()?;
        if d.session.0.is_cancelled()
            || !d.session.0.same_operation(&s.session.0)
            || s.generation != d.generation
            || s.id != d.id
        {
            self.revoke();
            return None;
        }
        self.active.as_mut()
    }

    pub fn begin(&mut self, s: Selection<'_>, base: Snapshot<'_>) -> bool {
        if self.active.is_some() {
            self.current(s);
            return false;
        }
        if self.pending.is_some() || !base.matches(s) {
            return false;
        }
        self.active = Some(Draft {
            session: s.session.clone(),
            generation: s.generation,
            id: s.id.into(),
            revision: base.revision.into(),
            original: base.body.into(),
            changed: None,
            phase: Phase::Editing,
            qualification: Qualification::Absent,
        });
        true
    }

    pub fn draft(&mut self, s: Selection<'_>) -> Option<&str> {
        self.current(s)?.changed.as_deref()
    }

    /// Freeze independently approved synthetic policy before changing a draft.
    /// The returned observation generation is process-local. The trusted driver
    /// must obtain fresh evidence for it, never relabel or persist evidence,
    /// and revoke on any endpoint, account, build, policy or selection change.
    pub fn request_qualification(&mut self, s: Selection<'_>, approved: Pair) -> Option<u64> {
        let d = self.current(s)?;
        if !matches!(d.phase, Phase::Editing) {
            return None;
        }
        if d.changed.is_some() || !matches!(d.qualification, Qualification::Absent) {
            self.revoke();
            return None;
        }
        let generation = next_observation()?;
        d.qualification = Qualification::Awaiting {
            approved,
            generation,
        };
        Some(generation)
    }

    /// Complete exactly one observation. A synthetic match cannot authorize
    /// a real write. Stale or rejected evidence retires the editing draft.
    pub fn qualify_synthetic(&mut self, s: Selection<'_>, observation: Evidence) -> bool {
        let Some(d) = self.current(s) else {
            return false;
        };
        if !matches!(d.phase, Phase::Editing) {
            return false;
        }
        if let Qualification::Awaiting {
            approved,
            generation,
        } = d.qualification
            && matched_pair::assess(
                Some(approved),
                generation,
                Some(observation),
                Operation::PersonalSecureNoteBody,
            ) == Assessment::SyntheticV1Match
        {
            d.qualification = Qualification::SyntheticPersonalEdit;
            return true;
        }
        self.revoke();
        false
    }

    /// Invalid input clears any previous dispatchable change.
    pub fn change(&mut self, s: Selection<'_>, body: &str) -> bool {
        let Some(d) = self.current(s) else {
            return false;
        };
        if !matches!(d.phase, Phase::Editing) {
            return false;
        }
        if matches!(d.qualification, Qualification::Awaiting { .. }) {
            self.revoke();
            return false;
        }
        d.changed = (valid_text(body) && d.original != body).then(|| body.into());
        d.changed.is_some()
    }

    /// The trusted driver must re-read the selected note before dispatch and
    /// consume the borrowed request synchronously, once. Comparing this
    /// observation cannot protect against a later concurrent server write.
    pub fn dispatch(&mut self, s: Selection<'_>, fresh: Snapshot<'_>) -> Option<Dispatch<'_>> {
        let d = self.current(s)?;
        if !matches!(d.phase, Phase::Editing) {
            return None;
        }
        d.changed.as_ref()?;
        if !matches!(d.qualification, Qualification::SyntheticPersonalEdit) || !fresh.matches(s) {
            self.revoke();
            return None;
        }
        if fresh.revision != d.revision {
            // Nothing was sent. Retain the draft only for explicit reconciliation.
            d.phase = Phase::Conflict;
            return None;
        }
        if fresh.body != d.original {
            // Two bodies for one revision make the baseline unreliable.
            self.revoke();
            return None;
        }
        d.phase = Phase::Sent;
        let marker = Arc::new(());
        self.pending = Some(marker.clone());
        if !self.transition(true) {
            return None;
        }
        self.current(s)?;
        let d = self.active.as_ref()?;
        Some(Dispatch {
            id: &d.id,
            expected_revision: &d.revision,
            body: d.changed.as_deref()?,
            attempt: Attempt(marker),
        })
    }

    fn owns(&self, a: &Attempt) -> bool {
        self.pending.as_ref().is_some_and(|p| Arc::ptr_eq(p, &a.0))
    }

    /// Only an explicit, definitive rejection qualifies as conflict.
    pub fn conflict(&mut self, s: Selection<'_>, attempt: Attempt) -> bool {
        if !self.owns(&attempt) {
            return false;
        }
        let Some(d) = self.current(s) else {
            return false;
        };
        d.phase = Phase::Conflict;
        self.transition(false)
    }

    /// User accepted a fresh baseline after comparing the retained draft.
    /// Never carry the old qualification or change into the next dispatch automatically.
    pub fn reconcile(&mut self, s: Selection<'_>, fresh: Snapshot<'_>) -> bool {
        let Some(d) = self.current(s) else {
            return false;
        };
        if !matches!(d.phase, Phase::Conflict) || !fresh.matches(s) || fresh.revision == d.revision
        {
            return false;
        }
        self.revoke();
        self.begin(s, fresh)
    }

    pub fn unknown(&mut self, attempt: Attempt) {
        if self.owns(&attempt) {
            self.revoke();
        }
    }

    /// Acknowledgement only starts a new observation, never marks success.
    pub fn acknowledge(
        &mut self,
        s: Selection<'_>,
        attempt: Attempt,
        revision: &str,
    ) -> Option<Readback> {
        if !self.owns(&attempt) {
            return None;
        }
        let d = self.current(s)?;
        if !is_valid_item_id(revision) || d.revision == revision {
            self.revoke();
            return None;
        }
        d.phase = Phase::Checking;
        Some(Readback {
            attempt,
            revision: revision.into(),
        })
    }

    /// Supply a fresh observation obtained specifically for this handle.
    /// On read failure or interruption call revoke, retaining the pending case.
    pub fn verify(&mut self, s: Selection<'_>, check: Readback, fresh: Snapshot<'_>) -> bool {
        if !self.owns(&check.attempt) {
            return false;
        }
        let Some(d) = self.current(s) else {
            return false;
        };
        let success = matches!(d.phase, Phase::Checking)
            && fresh.matches(s)
            && fresh.revision == check.revision
            && Some(fresh.body) == d.changed.as_deref();
        self.revoke();
        success && self.transition(false)
    }

    pub fn unresolved(&self) -> bool {
        self.pending.is_some()
    }

    pub fn pending_case(&self) -> Option<Case> {
        if self.active.is_some() {
            return None;
        }
        self.pending.clone().map(Case)
    }

    /// Explicit operator decision only. Clears a block, never publishes a
    /// successful save or reconstructs a draft.
    pub fn resolve(&mut self, session: &SessionPermit, case: &Case, _evidence: Resolution) -> bool {
        if session.0.is_cancelled()
            || self.active.is_some()
            || !self
                .pending
                .as_ref()
                .is_some_and(|p| Arc::ptr_eq(&case.0, p))
        {
            return false;
        }
        self.transition(false)
    }
}
