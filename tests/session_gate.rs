use deephatch_core::SessionGate;

#[test]
fn a_new_gate_cannot_issue_a_session_permit() {
    assert!(SessionGate::<&str>::new().permit().is_none());
    assert!(SessionGate::<&str>::default().permit().is_none());
}

#[test]
fn beginning_authentication_does_not_make_a_session_available() {
    let mut gate = SessionGate::<&str>::new();
    let _pending = gate.begin_unlock().expect("unlock attempt");
    assert!(gate.permit().is_none());
}

#[test]
fn successful_authentication_installs_a_session_for_native_work() {
    let mut gate = SessionGate::new();
    let pending = gate.begin_unlock().expect("unlock attempt");
    assert!(gate.finish_unlock(pending, Some("synthetic")));
    let permit = gate.permit().expect("unlocked permit");
    assert_eq!(
        gate.with_session(&permit, |value| *value),
        Some("synthetic")
    );
}

#[test]
fn failed_authentication_stays_locked_and_allows_a_retry() {
    let mut gate = SessionGate::<&str>::new();
    let pending = gate.begin_unlock().expect("unlock attempt");
    assert!(!gate.finish_unlock(pending, None));
    assert!(gate.permit().is_none());
    assert!(gate.begin_unlock().is_some());
}

#[test]
fn a_second_pending_attempt_cannot_replace_the_first() {
    let mut gate = SessionGate::new();
    let original = gate.begin_unlock().expect("original attempt");
    assert!(gate.begin_unlock().is_none());
    assert!(gate.finish_unlock(original, Some("synthetic")));
}

#[test]
fn an_unlocked_gate_does_not_start_another_unlock_attempt() {
    let mut gate = SessionGate::new();
    let pending = gate.begin_unlock().expect("unlock attempt");
    assert!(gate.finish_unlock(pending, Some("synthetic")));
    assert!(gate.begin_unlock().is_none());
}

#[test]
fn locking_revokes_pending_authentication_even_after_a_retry_starts() {
    let mut gate = SessionGate::new();
    let stale = gate.begin_unlock().expect("old attempt");
    gate.lock();
    let current = gate.begin_unlock().expect("new attempt");
    assert!(!gate.finish_unlock(stale, Some("stale")));
    assert!(gate.permit().is_none());
    assert!(gate.finish_unlock(current, Some("current")));
}

#[test]
fn locking_drops_the_session_and_repeated_lock_remains_locked() {
    use std::cell::Cell;

    struct TrackDrop<'a>(&'a Cell<usize>);
    impl Drop for TrackDrop<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    let drops = Cell::new(0);
    let mut gate = SessionGate::new();
    let pending = gate.begin_unlock().expect("unlock attempt");
    assert!(gate.finish_unlock(pending, Some(TrackDrop(&drops))));
    let old_permit = gate.permit().expect("unlocked permit");
    assert_eq!(drops.get(), 0);
    gate.lock();
    assert_eq!(drops.get(), 1);
    assert!(gate.permit().is_none());
    assert_eq!(
        gate.with_session(&old_permit, |_| panic!("stale work ran")),
        None::<()>
    );
    gate.lock();
    assert_eq!(drops.get(), 1);
    assert!(gate.permit().is_none());
}

#[test]
fn access_from_a_previous_unlock_does_not_cross_into_a_new_session() {
    let mut gate = SessionGate::new();
    let first = gate.begin_unlock().expect("first attempt");
    assert!(gate.finish_unlock(first, Some("first")));
    let stale_permit = gate.permit().expect("first permit").clone();
    gate.lock();
    let second = gate.begin_unlock().expect("second attempt");
    assert!(gate.finish_unlock(second, Some("second")));
    assert_eq!(
        gate.with_session(&stale_permit, |_| panic!("stale work ran")),
        None::<()>
    );
    let current_permit = gate.permit().expect("current permit");
    assert_eq!(
        gate.with_session(&current_permit, |value| *value),
        Some("second")
    );
}

#[test]
fn an_attempt_from_another_gate_cannot_install_or_cancel_my_session() {
    let mut gate = SessionGate::new();
    let mut other = SessionGate::<&str>::new();
    let pending = gate.begin_unlock().expect("local attempt");
    let foreign = other.begin_unlock().expect("foreign attempt");
    assert!(!gate.finish_unlock(foreign, Some("foreign")));
    assert!(gate.permit().is_none());
    assert!(gate.finish_unlock(pending, Some("local")));
}

#[test]
fn an_unlocked_gate_rejects_another_gates_permit() {
    let mut gate = SessionGate::new();
    let mut other = SessionGate::new();
    let own = gate.begin_unlock().expect("own attempt");
    let foreign = other.begin_unlock().expect("foreign attempt");
    assert!(gate.finish_unlock(own, Some("local")));
    assert!(other.finish_unlock(foreign, Some("foreign")));
    let foreign_permit = other.permit().expect("foreign permit");
    assert_eq!(
        gate.with_session(&foreign_permit, |_| panic!("foreign work ran")),
        None::<()>
    );
}
