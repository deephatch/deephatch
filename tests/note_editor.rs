#[path = "support/note_qualification.rs"]
mod fixture;
use deephatch_core::matched_pair::{Evidence, Server};
use deephatch_core::{SessionGate, SessionPermit, note_editor::*};
use fixture::{PAIR, evidence, qualify};

fn unlock(g: &mut SessionGate<()>) -> SessionPermit {
    let a = g.begin_unlock().unwrap();
    assert!(g.finish_unlock(a, Some(())));
    g.permit().unwrap()
}

fn selection(p: &SessionPermit) -> Selection<'_> {
    Selection {
        session: p,
        generation: 1,
        id: "a",
    }
}
fn note<'a>(revision: &'a str, body: &'a str) -> Snapshot<'a> {
    Snapshot {
        id: "a",
        revision,
        body,
        personal_secure_note: true,
    }
}
fn started(s: Selection<'_>) -> Editor {
    let mut e = Editor::default();
    assert!(e.begin(s, note("01", "old")));
    qualify(&mut e, s);
    assert!(e.change(s, "new"));
    e
}

#[test]
fn only_valid_selected_personal_snapshot_and_changed_bounded_text() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = Editor::default();
    let base = note("01", "old");
    for bad in [
        Snapshot { id: "b", ..base },
        Snapshot {
            personal_secure_note: false,
            ..base
        },
        note("", "old"),
        note("  ", "old"),
        note(&"r".repeat(129), "old"),
        note("01", ""),
        note("01", &"a".repeat(4097)),
    ] {
        assert!(!e.begin(s, bad));
    }
    assert!(!e.begin(Selection { generation: 0, ..s }, base));
    assert!(e.begin(s, base));
    assert!(e.dispatch(s, note("01", "old")).is_none());
    for bad in ["", " ", "x\0", "old", &"é".repeat(2049)] {
        assert!(!e.change(s, bad));
        assert!(e.dispatch(s, note("01", "old")).is_none());
    }
    assert!(e.change(s, &"é".repeat(2048)));
    assert!(!e.change(s, "old"));
    assert!(e.dispatch(s, note("01", "old")).is_none());
}

#[test]
fn exact_request_once_then_separate_readback() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = started(s);
    let request = e.dispatch(s, note("01", "old")).unwrap();
    assert!(request.id == "a" && request.expected_revision == "01" && request.body == "new");
    let a = request.attempt;
    assert!(e.dispatch(s, note("01", "old")).is_none());
    assert!(!e.change(s, "different"));
    let check = e.acknowledge(s, a, "1").unwrap();
    assert!(e.dispatch(s, note("01", "old")).is_none());
    assert!(e.verify(s, check, note("1", "new")));
    assert!(e.draft(s).is_none() && !e.unresolved());
}

#[test]
fn conflict_preserves_draft_until_fresh_reconciliation_and_explicit_change() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = started(s);
    let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
    assert!(e.conflict(s, a));
    assert!(e.draft(s) == Some("new"));
    assert!(!e.begin(s, note("02", "theirs")));
    assert!(!e.change(s, "overwrite"));
    assert!(!e.reconcile(s, note("01", "old")));
    assert!(e.dispatch(s, note("01", "old")).is_none());
    assert!(e.reconcile(s, note("02", "theirs")));
    assert!(e.dispatch(s, note("02", "theirs")).is_none());
    qualify(&mut e, s);
    assert!(e.change(s, "combined"));
    assert!(
        e.dispatch(s, note("02", "theirs"))
            .unwrap()
            .expected_revision
            == "02"
    );
}

#[test]
fn wrong_readback_or_unusable_ack_never_confirms() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    for ack in ["", "01", "  "] {
        let mut e = started(s);
        let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
        assert!(e.acknowledge(s, a, ack).is_none() && e.unresolved());
    }
    let good = note("02", "new");
    for bad in [
        Snapshot { id: "b", ..good },
        Snapshot {
            personal_secure_note: false,
            ..good
        },
        note("2", "new"),
        note("02", "old"),
    ] {
        let mut e = started(s);
        let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
        let check = e.acknowledge(s, a, "02").unwrap();
        assert!(!e.verify(s, check, bad) && e.unresolved());
        assert!(e.dispatch(s, note("01", "old")).is_none());
    }
}

#[test]
fn lock_invalidates_session_and_pending_attempt_survives_only_as_block() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = started(s);
    let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
    g.lock();
    assert!(e.draft(s).is_none());
    e.revoke();
    let q = unlock(&mut g);
    let fresh = selection(&q);
    assert!(e.acknowledge(fresh, a, "02").is_none());
    assert!(e.unresolved() && !e.begin(fresh, note("02", "new")));
    let case = e.pending_case().unwrap();
    assert!(!e.resolve(&p, &case, Resolution::ConfirmedNoCommit));
    assert!(e.resolve(&q, &case, Resolution::ConfirmedNoCommit));
    assert!(e.dispatch(fresh, note("01", "old")).is_none());
    assert!(e.begin(fresh, note("02", "new")));
}

#[test]
fn wrong_context_revokes_and_late_result_cannot_complete_new_work() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut h = SessionGate::new();
    let q = unlock(&mut h);
    for mismatch in [
        Selection { id: "b", ..s },
        Selection { generation: 2, ..s },
        selection(&q),
    ] {
        let mut e = started(s);
        assert!(e.dispatch(mismatch, note("01", "old")).is_none() && e.draft(s).is_none());
    }
    let mut e = started(s);
    let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
    let check = e.acknowledge(s, a, "02").unwrap();
    e.revoke();
    let case = e.pending_case().unwrap();
    assert!(e.resolve(&p, &case, Resolution::CommitReconciled));
    assert!(e.begin(s, note("02", "new")));
    qualify(&mut e, s);
    assert!(e.change(s, "third"));
    let later = e.dispatch(s, note("02", "new")).unwrap().attempt;
    assert!(!e.verify(s, check, note("02", "new")));
    e.unknown(later);
    assert!(!e.resolve(&p, &case, Resolution::ConfirmedNoCommit));
    assert!(e.unresolved());
}

#[test]
fn changed_selection_during_dispatch_drops_plaintext_even_on_duplicate_command() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let other = Selection { generation: 2, ..s };
    let mut e = started(s);
    let a = e.dispatch(s, note("01", "old")).unwrap().attempt;
    assert!(e.dispatch(other, note("01", "old")).is_none());
    assert!(e.draft(s).is_none());
    assert!(!e.conflict(s, a) && e.unresolved());
    let mut e = started(s);
    assert!(!e.begin(other, note("02", "new")));
    assert!(e.draft(s).is_none());
}

#[test]
fn explicit_unknown_and_conflict_follow_different_lock_paths() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut unknown = started(s);
    let a = unknown.dispatch(s, note("01", "old")).unwrap().attempt;
    unknown.unknown(a);
    let mut conflict = started(s);
    let a = conflict.dispatch(s, note("01", "old")).unwrap().attempt;
    assert!(conflict.conflict(s, a));
    g.lock();
    unknown.revoke();
    conflict.revoke();
    assert!(unknown.draft(s).is_none() && conflict.draft(s).is_none());
    let q = unlock(&mut g);
    assert!(!unknown.begin(selection(&q), note("01", "old")));
    assert!(conflict.begin(selection(&q), note("02", "fresh")));
}

#[test]
fn reject_controls_except_line_feed_and_horizontal_tab() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    for body in ["a\rb", "a\u{1b}", "a\u{7f}", "a\u{85}b"] {
        let mut e = Editor::default();
        assert!(!e.begin(s, note("01", body)));
        assert!(e.begin(s, note("01", "old")));
        assert!(!e.change(s, body));
    }
    let mut e = Editor::default();
    assert!(e.begin(s, note("01", "a\tb")));
    assert!(e.change(s, "a\nb"));
}

#[test]
fn changed_revision_before_send_needs_review_and_an_explicit_new_change() {
    let mut gate = SessionGate::new();
    let permit = unlock(&mut gate);
    let s = selection(&permit);
    for fresh in [note("02", "old"), note("02", "theirs"), note("02", "new")] {
        let mut e = started(s);
        assert!(e.dispatch(s, fresh).is_none());
        assert!(!e.unresolved() && e.draft(s) == Some("new"));
        assert!(!e.change(s, "silent retry"));
        assert!(e.dispatch(s, note("01", "old")).is_none());
        assert!(!e.reconcile(s, note("01", "old")));
        assert!(e.reconcile(s, fresh));
        assert!(e.dispatch(s, fresh).is_none());
        qualify(&mut e, s);
        assert!(e.change(s, "reviewed"));
        let request = e.dispatch(s, fresh).unwrap();
        assert!(request.expected_revision == "02" && request.body == "reviewed");
    }
}

#[test]
fn unusable_observation_or_inconsistent_body_revokes_dispatchable_draft() {
    let mut gate = SessionGate::new();
    let permit = unlock(&mut gate);
    let s = selection(&permit);
    let base = note("01", "old");
    for fresh in [
        Snapshot { id: "b", ..base },
        Snapshot {
            personal_secure_note: false,
            ..base
        },
        note("02", ""),
        note("", "old"),
        note("01", "new"),
        note("01", "OLD"),
        note("01", "old "),
        note("02", &"x".repeat(4097)),
    ] {
        let mut e = started(s);
        assert!(e.dispatch(s, fresh).is_none());
        assert!(!e.unresolved() && e.draft(s).is_none());
        assert!(!e.change(s, "retry"));
        assert!(e.dispatch(s, base).is_none());
        assert!(!e.reconcile(s, note("02", "new")));
    }
}

#[test]
fn ordinary_draft_cannot_dispatch_or_reuse_a_denied_change() {
    let mut gate = SessionGate::new();
    let permit = unlock(&mut gate);
    let s = selection(&permit);
    let mut e = Editor::default();
    assert!(e.begin(s, note("01", "old")) && e.change(s, "new"));
    assert!(e.dispatch(s, note("01", "old")).is_none());
    assert!(!e.unresolved() && e.draft(s).is_none());
    assert!(e.dispatch(s, note("01", "old")).is_none());
}

#[test]
fn unsupported_incomplete_or_mismatched_observation_retires_draft() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = Editor::default();
    let base = note("01", "old");
    for server in [
        Server::UpstreamVaultwarden,
        Server::Unknown,
        Server::Bitwarden,
    ] {
        assert!(e.begin(s, base));
        let mut approved = PAIR;
        approved.server = server;
        let mut observed = evidence(e.request_qualification(s, approved).unwrap());
        observed.observed = approved;
        assert!(!e.qualify_synthetic(s, observed));
        assert!(!e.change(s, "new") && e.dispatch(s, base).is_none() && !e.unresolved());
    }
    let mutations: [fn(&mut Evidence); 6] = [
        |v| v.checks.exact_revision = false,
        |v| v.checks.all_writers = false,
        |v| v.checks.key_rotation = false,
        |v| v.checks.related_changes = false,
        |v| v.observed.server_build = [3; 32],
        |v| v.generation = 0,
    ];
    for mutate in mutations {
        assert!(e.begin(s, base));
        let mut observed = evidence(e.request_qualification(s, PAIR).unwrap());
        mutate(&mut observed);
        assert!(!e.qualify_synthetic(s, observed));
        assert!(e.request_qualification(s, PAIR).is_none());
        assert!(!e.change(s, "new") && e.dispatch(s, base).is_none() && !e.unresolved());
    }
}

#[test]
fn prior_observation_cannot_be_replayed_after_revoke_or_across_editors_and_unlocks() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = Editor::default();
    let base = note("01", "old");
    assert!(e.begin(s, base));
    let old = evidence(e.request_qualification(s, PAIR).unwrap());
    assert!(e.qualify_synthetic(s, old));
    e.revoke();
    assert!(e.begin(s, base));
    assert_ne!(e.request_qualification(s, PAIR), Some(old.generation));
    assert!(!e.qualify_synthetic(s, old));
    g.lock();
    let q = unlock(&mut g);
    let current = selection(&q);
    let mut other = Editor::default();
    assert!(other.begin(current, base));
    let fresh = evidence(other.request_qualification(current, PAIR).unwrap());
    assert!(!other.qualify_synthetic(current, old));
    assert!(!other.qualify_synthetic(current, fresh));
    assert!(!other.change(current, "retry") && other.dispatch(current, base).is_none());
    assert!(!other.unresolved());
}

#[test]
fn stale_context_and_late_or_replaced_policy_cannot_authorize_an_edit() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut h = SessionGate::new();
    let q = unlock(&mut h);
    let mut e = Editor::default();
    let base = note("01", "old");
    for mismatch in [
        Selection { id: "b", ..s },
        Selection { generation: 2, ..s },
        selection(&q),
    ] {
        assert!(e.begin(s, base));
        let observation = evidence(e.request_qualification(s, PAIR).unwrap());
        assert!(!e.qualify_synthetic(mismatch, observation));
        assert!(!e.qualify_synthetic(s, observation));
        assert!(!e.change(s, "new"));
    }
    assert!(e.begin(s, base));
    let observation = evidence(e.request_qualification(s, PAIR).unwrap());
    assert!(!e.change(s, "too soon"));
    assert!(!e.qualify_synthetic(s, observation));
    assert!(e.begin(s, base) && e.change(s, "unqualified"));
    assert!(e.request_qualification(s, PAIR).is_none());
    assert!(e.dispatch(s, base).is_none());
    let mut e = started(s);
    let mut stock = PAIR;
    stock.server = Server::UpstreamVaultwarden;
    assert!(e.request_qualification(s, stock).is_none());
    assert!(e.dispatch(s, base).is_none() && !e.unresolved());
}

#[test]
fn conflict_review_preserves_text_but_never_carries_qualification() {
    let mut g = SessionGate::new();
    let p = unlock(&mut g);
    let s = selection(&p);
    let mut e = started(s);
    let fresh = note("02", "theirs");
    assert!(e.dispatch(s, fresh).is_none());
    assert!(e.request_qualification(s, PAIR).is_none());
    assert_eq!(e.draft(s), Some("new"));
    assert!(e.reconcile(s, fresh));
    assert!(e.change(s, "reviewed"));
    assert!(e.dispatch(s, fresh).is_none() && !e.unresolved());
    assert!(e.draft(s).is_none());
}
