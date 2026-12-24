//! One synthetic item and an optional synthetic attachment, with a test-only restart harness.
//! Recovery receives a retained journal entry and observations. The fake server
//! illustrates the guarantees an observation would need to provide.

#[path = "resume_model/process_restart.rs"]
mod process_restart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Scope {
    plan: u8,
    destination: u8,
}

const TARGET: Scope = Scope {
    plan: 1,
    destination: 1,
};
const OTHER_PLAN: Scope = Scope { plan: 2, ..TARGET };
const OTHER_DESTINATION: Scope = Scope {
    destination: 2,
    ..TARGET
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Attempt {
    scope: Scope,
    number: u8,
}

const FIRST: Attempt = Attempt {
    scope: TARGET,
    number: 1,
};
const SECOND: Attempt = Attempt { number: 2, ..FIRST };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Parent(usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Intent(Attempt),
    Confirmed(Attempt, Parent),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attachment {
    NotRequired,
    Pending,
    Intent(Upload),
    Confirmed(Upload),
}

// One attachment slot per synthetic plan. Both the adopted parent and the
// exact item attempt are part of each independent upload identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Upload {
    item: Attempt,
    parent: Parent,
    number: u8,
}

#[derive(Clone, Copy)]
enum UploadEvidence {
    Stored(Upload),
    TerminalNoStore(Upload),
    Snapshot,
    Unavailable,
}

struct Journal {
    item: Item,
    attachment: Attachment,
}

#[derive(Debug, PartialEq, Eq)]
enum Report {
    ItemUnresolved,
    AttachmentPending(Parent),
    AttachmentUnresolved(Parent),
    Complete(Parent),
}

impl Journal {
    fn report(&self, scope: Scope) -> Report {
        let Item::Confirmed(attempt, parent) = self.item else {
            return Report::ItemUnresolved;
        };
        if attempt.scope != scope {
            return Report::ItemUnresolved;
        }
        match self.attachment {
            Attachment::NotRequired => Report::Complete(parent),
            Attachment::Pending => Report::AttachmentPending(parent),
            Attachment::Confirmed(upload) if upload.item == attempt && upload.parent == parent => {
                Report::Complete(parent)
            }
            Attachment::Intent(_) | Attachment::Confirmed(_) => {
                Report::AttachmentUnresolved(parent)
            }
        }
    }

    fn begin_attachment(&mut self, scope: Scope) -> Option<Parent> {
        let Report::AttachmentPending(parent) = self.report(scope) else {
            return None;
        };
        let Item::Confirmed(item, _) = self.item else {
            return None;
        };
        self.attachment = Attachment::Intent(Upload {
            item,
            parent,
            number: 1,
        });
        Some(parent)
    }

    // Model a retained transition before handing a new intent to the fake
    // server. An interruption before dispatch still leaves an unknown outcome.
    fn reconcile_attachment(
        &mut self,
        scope: Scope,
        observations: &[UploadEvidence],
    ) -> Option<Upload> {
        let (Item::Confirmed(item, parent), Attachment::Intent(current)) =
            (self.item, self.attachment)
        else {
            return None;
        };
        if item.scope != scope || current.item != item || current.parent != parent {
            return None;
        }
        match observations {
            [UploadEvidence::Stored(found)] if *found == current => {
                self.attachment = Attachment::Confirmed(current);
                None
            }
            [UploadEvidence::TerminalNoStore(ended)] if *ended == current => {
                let next = Upload {
                    number: current.number.checked_add(1)?,
                    ..current
                };
                self.attachment = Attachment::Intent(next);
                Some(next)
            }
            _ => None,
        }
    }
}

enum Observation {
    Committed(Attempt, Parent),
    TerminalNoCommit(Attempt),
    Snapshot,
    Unavailable,
}

#[derive(Debug, PartialEq, Eq)]
enum Create {
    InFlight,
    Terminal,
    Committed(Parent),
}

#[derive(Default)]
struct Server {
    creates: Vec<(Attempt, Create)>,
}

impl Server {
    fn dispatch(&mut self, journal: &Journal) -> usize {
        let Item::Intent(attempt) = journal.item else {
            panic!("dispatch requires a recorded intent");
        };
        let request = self.creates.len();
        self.creates.push((attempt, Create::InFlight));
        request
    }

    fn commit(&mut self, request: usize) -> Parent {
        let (_, state) = &mut self.creates[request];
        assert_eq!(*state, Create::InFlight);
        let parent = Parent(request);
        *state = Create::Committed(parent);
        parent
    }

    fn terminate(&mut self, request: usize) {
        let (_, state) = &mut self.creates[request];
        assert_eq!(*state, Create::InFlight);
        *state = Create::Terminal;
    }

    fn observe(&self, target: Attempt) -> Vec<Observation> {
        self.creates
            .iter()
            .filter(|(attempt, _)| *attempt == target)
            .map(|(attempt, state)| match *state {
                Create::InFlight => Observation::Snapshot,
                Create::Terminal => Observation::TerminalNoCommit(*attempt),
                Create::Committed(parent) => Observation::Committed(*attempt, parent),
            })
            .collect()
    }
}

fn start(server: &mut Server, attachment: Attachment) -> (Journal, usize) {
    let journal = Journal {
        item: Item::Intent(FIRST),
        attachment,
    };
    let request = server.dispatch(&journal);
    (journal, request)
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Wait,
    Adopt(Attempt, Parent),
    Retry(Attempt),
}

fn reconcile(journal: &Journal, scope: Scope, observations: &[Observation]) -> Decision {
    let Item::Intent(attempt) = journal.item else {
        return Decision::Wait;
    };
    if attempt.scope != scope {
        return Decision::Wait;
    }
    match observations {
        [Observation::Committed(found, parent)] if *found == attempt => {
            Decision::Adopt(attempt, *parent)
        }
        [Observation::TerminalNoCommit(ended)] if *ended == attempt => {
            match attempt.number.checked_add(1) {
                Some(number) => Decision::Retry(Attempt { number, ..attempt }),
                None => Decision::Wait,
            }
        }
        _ => Decision::Wait,
    }
}

fn resume(server: &mut Server, journal: &mut Journal, scope: Scope, observations: &[Observation]) {
    match reconcile(journal, scope, observations) {
        Decision::Wait => {}
        Decision::Adopt(attempt, parent) => {
            journal.item = Item::Confirmed(attempt, parent);
        }
        Decision::Retry(next) => {
            journal.item = Item::Intent(next);
            server.dispatch(journal);
        }
    }
}

#[test]
fn response_lost_after_commit_restart_adopts_existing_item() {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::NotRequired);

    let original = server.commit(request);
    let observations = server.observe(FIRST);
    assert_eq!(journal.report(TARGET), Report::ItemUnresolved);

    resume(&mut server, &mut journal, TARGET, &observations);

    assert_eq!(server.creates, [(FIRST, Create::Committed(original))]);
    assert_eq!(journal.item, Item::Confirmed(FIRST, original));
    assert_eq!(journal.report(TARGET), Report::Complete(original));

    resume(
        &mut server,
        &mut journal,
        TARGET,
        &[Observation::Unavailable],
    );
    assert_eq!(server.creates.len(), 1);
    assert_eq!(journal.report(TARGET), Report::Complete(original));
    assert_eq!(journal.report(OTHER_DESTINATION), Report::ItemUnresolved);
}

#[test]
fn temporary_absence_while_first_attempt_can_commit_does_not_retry() {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::NotRequired);

    let snapshot = server.observe(FIRST);
    resume(&mut server, &mut journal, TARGET, &snapshot);
    assert_eq!(server.creates, [(FIRST, Create::InFlight)]);
    assert_eq!(journal.item, Item::Intent(FIRST));
    assert_eq!(journal.report(TARGET), Report::ItemUnresolved);

    let original = server.commit(request);
    let observations = server.observe(FIRST);
    resume(&mut server, &mut journal, TARGET, &observations);
    assert_eq!(server.creates, [(FIRST, Create::Committed(original))]);
    assert_eq!(journal.report(TARGET), Report::Complete(original));
}

#[test]
fn terminal_no_commit_allows_one_new_recorded_attempt() {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::NotRequired);
    server.terminate(request);
    let terminal = server.observe(FIRST);

    resume(&mut server, &mut journal, TARGET, &terminal);

    assert_eq!(journal.item, Item::Intent(SECOND));
    assert_eq!(
        server.creates,
        [(FIRST, Create::Terminal), (SECOND, Create::InFlight)]
    );

    // Restart again while the new attempt is in flight, with either old or absent evidence.
    resume(&mut server, &mut journal, TARGET, &terminal);
    resume(
        &mut server,
        &mut journal,
        TARGET,
        &[Observation::Unavailable],
    );
    assert_eq!(server.creates.len(), 2);
    assert_eq!(journal.item, Item::Intent(SECOND));
    assert_eq!(journal.report(TARGET), Report::ItemUnresolved);

    let parent = server.commit(request + 1);
    let observations = server.observe(SECOND);
    resume(&mut server, &mut journal, TARGET, &observations);
    assert_eq!(
        server.creates,
        [
            (FIRST, Create::Terminal),
            (SECOND, Create::Committed(parent))
        ]
    );
    assert_eq!(journal.report(TARGET), Report::Complete(parent));
}

#[test]
fn unknown_mismatched_and_conflicting_observations_leave_the_item_unresolved() {
    use Observation::{Committed, Snapshot, TerminalNoCommit, Unavailable};

    let mut server = Server::default();
    let (mut journal, _) = start(&mut server, Attachment::Pending);
    let mut assert_unresolved = |scope, observations: &[Observation]| {
        resume(&mut server, &mut journal, scope, observations);
        assert_eq!(server.creates, [(FIRST, Create::InFlight)]);
        assert_eq!(journal.item, Item::Intent(FIRST));
        assert_eq!(journal.report(scope), Report::ItemUnresolved);
        assert_eq!(journal.begin_attachment(scope), None);
    };

    assert_unresolved(TARGET, &[]);
    assert_unresolved(TARGET, &[Unavailable]);
    assert_unresolved(TARGET, &[Snapshot]);
    assert_unresolved(TARGET, &[Committed(SECOND, Parent(2))]);
    assert_unresolved(TARGET, &[TerminalNoCommit(SECOND)]);
    assert_unresolved(
        TARGET,
        &[Committed(FIRST, Parent(1)), TerminalNoCommit(FIRST)],
    );

    for scope in [OTHER_PLAN, OTHER_DESTINATION] {
        let foreign = Attempt { scope, ..FIRST };
        assert_unresolved(TARGET, &[Committed(foreign, Parent(1))]);
        assert_unresolved(TARGET, &[TerminalNoCommit(foreign)]);
        assert_unresolved(scope, &[Committed(foreign, Parent(1))]);
        assert_unresolved(scope, &[TerminalNoCommit(foreign)]);
        assert_unresolved(scope, &[Committed(FIRST, Parent(1))]);
        assert_unresolved(scope, &[TerminalNoCommit(FIRST)]);
    }
}

#[test]
fn multiple_commits_for_one_attempt_leave_the_item_unresolved() {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::Pending);
    // Seed a duplicate from outside recovery to exercise non-unique evidence.
    let duplicate = server.dispatch(&journal);
    let original_parent = server.commit(request);
    let duplicate_parent = server.commit(duplicate);
    let observations = server.observe(FIRST);

    resume(&mut server, &mut journal, TARGET, &observations);

    assert_eq!(
        server.creates,
        [
            (FIRST, Create::Committed(original_parent)),
            (FIRST, Create::Committed(duplicate_parent)),
        ]
    );
    assert_eq!(journal.item, Item::Intent(FIRST));
    assert_eq!(journal.report(TARGET), Report::ItemUnresolved);
    assert_eq!(journal.begin_attachment(TARGET), None);
}

#[test]
fn attachments_wait_for_recorded_parent_identity() {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::Pending);
    assert_eq!(journal.begin_attachment(TARGET), None);

    let parent = server.commit(request);
    let observations = server.observe(FIRST);

    // An adoption decision can be lost before updating the journal.
    assert_eq!(
        reconcile(&journal, TARGET, &observations),
        Decision::Adopt(FIRST, parent)
    );
    assert_eq!(journal.begin_attachment(TARGET), None);
    resume(
        &mut server,
        &mut journal,
        TARGET,
        &[Observation::Unavailable],
    );
    assert_eq!(journal.report(TARGET), Report::ItemUnresolved);
    assert_eq!(journal.begin_attachment(TARGET), None);

    resume(&mut server, &mut journal, TARGET, &observations);
    assert_eq!(journal.report(TARGET), Report::AttachmentPending(parent));
    assert_eq!(journal.begin_attachment(OTHER_PLAN), None);
    assert_eq!(journal.begin_attachment(OTHER_DESTINATION), None);
    assert_eq!(journal.begin_attachment(TARGET), Some(parent));

    // An attachment intent with no outcome remains unresolved on restart.
    resume(&mut server, &mut journal, TARGET, &observations);
    assert_eq!(journal.report(TARGET), Report::AttachmentUnresolved(parent));
    assert_eq!(journal.begin_attachment(TARGET), None);
    assert_eq!(server.creates, [(FIRST, Create::Committed(parent))]);
}

fn started_upload() -> (Journal, Upload) {
    let mut server = Server::default();
    let (mut journal, request) = start(&mut server, Attachment::Pending);
    let parent = server.commit(request);
    let evidence = server.observe(FIRST);
    resume(&mut server, &mut journal, TARGET, &evidence);
    assert_eq!(journal.begin_attachment(TARGET), Some(parent));
    let Attachment::Intent(upload) = journal.attachment else {
        panic!("missing recorded upload intent");
    };
    (journal, upload)
}

#[test]
fn lost_attachment_reply_is_adopted_once_and_never_replayed() {
    use UploadEvidence::*;
    let (mut journal, upload) = started_upload();
    // The server stores the attachment, but the client loses the reply and
    // retains only the upload intent. Temporary absence does not permit resend.
    let stored = [Stored(upload)];
    for evidence in [&[][..], &[Unavailable], &[Snapshot], &stored, &stored] {
        assert_eq!(journal.reconcile_attachment(TARGET, evidence), None);
        assert_eq!(journal.begin_attachment(TARGET), None);
    }
    assert_eq!(journal.report(TARGET), Report::Complete(upload.parent));
    assert_eq!(journal.report(OTHER_PLAN), Report::ItemUnresolved);
    assert_eq!(
        journal.reconcile_attachment(TARGET, &[TerminalNoStore(upload)]),
        None
    );
    assert_eq!(journal.report(TARGET), Report::Complete(upload.parent));
}

#[test]
fn stale_cross_scope_and_conflicting_upload_proofs_never_complete_or_retry() {
    use UploadEvidence::*;
    let (mut journal, upload) = started_upload();
    for foreign in [
        Upload {
            item: SECOND,
            ..upload
        },
        Upload {
            item: Attempt {
                scope: OTHER_PLAN,
                ..FIRST
            },
            ..upload
        },
        Upload {
            item: Attempt {
                scope: OTHER_DESTINATION,
                ..FIRST
            },
            ..upload
        },
        Upload {
            parent: Parent(99),
            ..upload
        },
        Upload {
            number: 2,
            ..upload
        },
    ] {
        for evidence in [Stored(foreign), TerminalNoStore(foreign)] {
            assert_eq!(journal.reconcile_attachment(TARGET, &[evidence]), None);
        }
    }
    for scope in [OTHER_PLAN, OTHER_DESTINATION] {
        for proof in [Stored(upload), TerminalNoStore(upload)] {
            assert_eq!(journal.reconcile_attachment(scope, &[proof]), None);
        }
    }
    for proof in [Stored(upload), TerminalNoStore(upload), Unavailable] {
        assert_eq!(
            journal.reconcile_attachment(TARGET, &[Stored(upload), proof]),
            None
        );
    }
    assert_eq!(journal.attachment, Attachment::Intent(upload));
    assert_eq!(
        journal.report(TARGET),
        Report::AttachmentUnresolved(upload.parent)
    );
}

#[test]
fn only_terminal_upload_failure_allows_one_fresh_intent() {
    use UploadEvidence::*;
    let (mut journal, first) = started_upload();
    let failed = [TerminalNoStore(first)];
    let second = journal.reconcile_attachment(TARGET, &failed).unwrap();
    assert_eq!(second, Upload { number: 2, ..first });
    assert_eq!(journal.attachment, Attachment::Intent(second));
    // Crash after dispatch, before receiving a reply. Stale evidence cannot be reused.
    assert_eq!(journal.reconcile_attachment(TARGET, &failed), None);
    assert_eq!(journal.reconcile_attachment(TARGET, &[Stored(first)]), None);
    assert_eq!(journal.reconcile_attachment(TARGET, &[Snapshot]), None);
    assert_eq!(
        journal.report(TARGET),
        Report::AttachmentUnresolved(first.parent)
    );
    assert_eq!(
        journal.reconcile_attachment(TARGET, &[Stored(second)]),
        None
    );
    assert_eq!(journal.report(TARGET), Report::Complete(first.parent));
}

#[test]
fn exhausted_attempt_numbers_never_wrap_or_reuse_an_identity() {
    let last = Attempt {
        number: u8::MAX,
        ..FIRST
    };
    let mut journal = Journal {
        item: Item::Intent(last),
        attachment: Attachment::Pending,
    };
    assert_eq!(
        reconcile(&journal, TARGET, &[Observation::TerminalNoCommit(last)]),
        Decision::Wait
    );
    let end = Upload {
        item: last,
        parent: Parent(1),
        number: u8::MAX,
    };
    journal.item = Item::Confirmed(last, end.parent);
    journal.attachment = Attachment::Intent(end);
    assert_eq!(
        journal.reconcile_attachment(TARGET, &[UploadEvidence::TerminalNoStore(end)]),
        None
    );
    assert_eq!(journal.attachment, Attachment::Intent(end));
}
