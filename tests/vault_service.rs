use std::{sync::mpsc, thread, time::Instant};

use deephatch_core::{
    SessionPermit,
    clipboard_expiry::{CleanupOutcome, ConditionalClear, ConditionalClearResult, DEFAULT_EXPIRY},
    vault_service::{VaultLifecycleEvent, VaultLifecycleOutcome, VaultService},
};

type Service = VaultService<&'static str, &'static str, u64>;

#[derive(Default)]
struct Clipboard {
    next_owner: u64,
    current: Option<(u64, &'static str)>,
}

impl Clipboard {
    fn write(&mut self, text: &'static str) -> Result<Option<u64>, ()> {
        self.next_owner += 1;
        self.current = Some((self.next_owner, text));
        Ok(Some(self.next_owner))
    }
}

impl ConditionalClear<u64> for Clipboard {
    fn clear_if_current(&mut self, expected: u64) -> ConditionalClearResult {
        if self.current.is_some_and(|(owner, _)| owner == expected) {
            self.current = None;
            ConditionalClearResult::Cleared
        } else {
            ConditionalClearResult::NotCurrent
        }
    }
}

fn unlock(service: &mut Service, label: &'static str) -> SessionPermit {
    let attempt = service.begin_unlock().expect("unlock attempt");
    assert!(service.finish_unlock(attempt, Some(label)));
    service.permit().expect("active session permit")
}

#[test]
fn authentication_is_locked_until_the_current_attempt_succeeds() {
    let mut service = Service::new();
    assert!(service.permit().is_none());
    let attempt = service.begin_unlock().expect("first attempt");
    let signal = attempt.cancellation();
    assert!(!signal.is_cancelled());
    assert!(service.permit().is_none());
    assert!(service.begin_unlock().is_none());
    assert!(!service.finish_unlock(attempt, None));
    assert!(signal.is_cancelled());
    assert!(service.permit().is_none());

    let retry = service.begin_unlock().expect("retry");
    let signal = retry.cancellation();
    assert!(service.finish_unlock(retry, Some("authenticated")));
    assert!(signal.is_cancelled());
    assert!(!service.permit().unwrap().cancellation().is_cancelled());
}

#[test]
fn native_lock_events_cancel_authentication_before_an_immediate_retry() {
    for event in [
        VaultLifecycleEvent::SessionLock,
        VaultLifecycleEvent::Suspend,
        VaultLifecycleEvent::Resume,
    ] {
        let mut service = Service::new();
        let mut clipboard = Clipboard::default();
        let old = service.begin_unlock().expect("original attempt");
        let signal = old.cancellation();

        assert_eq!(
            service.on_native_event(event, &mut clipboard),
            VaultLifecycleOutcome::Locked(CleanupOutcome::NoPendingWrite)
        );
        assert!(signal.is_cancelled());
        let retry = service.begin_unlock().expect("retry");
        assert!(!service.finish_unlock(old, Some("obsolete session")));
        assert!(service.permit().is_none());
        assert!(service.finish_unlock(retry, Some("current session")));
        let current = service.permit().unwrap();
        assert_eq!(
            service.with_session(&current, |session, _| *session),
            Some("current session")
        );
    }
}

#[test]
fn authentication_that_finishes_after_a_new_session_is_discarded() {
    let mut service = Service::new();
    let old = service.begin_unlock().unwrap();
    service.lock(&mut Clipboard::default());
    let current = unlock(&mut service, "current session");

    assert!(!service.finish_unlock(old, Some("obsolete session")));
    assert_eq!(
        service.with_session(&current, |session, _| *session),
        Some("current session")
    );
    assert!(!current.cancellation().is_cancelled());
}

#[test]
fn native_lock_events_reject_late_results_and_drop_session_state() {
    for event in [
        VaultLifecycleEvent::SessionLock,
        VaultLifecycleEvent::Suspend,
        VaultLifecycleEvent::Resume,
    ] {
        let mut service = Service::new();
        let mut clipboard = Clipboard::default();
        let now = Instant::now();
        let old = unlock(&mut service, "previous session");
        assert!(service.complete_sync(&old, "previous index"));
        let old_timer = service
            .publish_clipboard(&old, now, "previous copy", |text| clipboard.write(text))
            .unwrap()
            .unwrap()
            .unwrap();

        // Pause synthetic native work at completion and resume it after re-unlock.
        let worker_permit = old.clone();
        let (started, ready) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let worker = thread::spawn(move || {
            let signal = worker_permit.cancellation();
            started.send(!signal.is_cancelled()).unwrap();
            resume.recv().unwrap();
            // Publication must be protected even when a worker finishes after cancellation.
            (
                worker_permit,
                signal.is_cancelled(),
                "late index",
                "late match",
                "late item",
                "late copy",
                "late approval",
            )
        });
        assert!(ready.recv().unwrap());

        assert_eq!(
            service.on_native_event(event, &mut clipboard),
            VaultLifecycleOutcome::Locked(CleanupOutcome::Attempted(
                ConditionalClearResult::Cleared
            ))
        );
        assert!(service.permit().is_none());
        assert!(clipboard.current.is_none());
        let current = unlock(&mut service, "current session");
        assert_eq!(
            service.with_session(&current, |_, index| index.copied()),
            Some(None)
        );
        assert!(service.complete_sync(&current, "current index"));
        let current_timer = service
            .publish_clipboard(&current, now, "current copy", |text| clipboard.write(text))
            .unwrap()
            .unwrap()
            .unwrap();

        release.send(()).unwrap();
        let (old, cancelled, index, search, item, copy, approval) = worker.join().unwrap();
        assert!(cancelled);
        assert!(!service.complete_sync(&old, index));
        assert!(!service.publish(&old, search, |_| panic!("late search published")));
        assert!(!service.publish(&old, item, |_| panic!("late item published")));
        assert!(!service.publish(&old, approval, |_| panic!("late approval published")));
        assert!(
            service
                .publish_clipboard(&old, now, copy, |text| clipboard.write(text))
                .is_none()
        );
        assert_eq!(
            service.on_clipboard_timer(&old_timer, now + DEFAULT_EXPIRY, &mut clipboard),
            CleanupOutcome::StaleTimer
        );
        assert_eq!(clipboard.current.unwrap().1, "current copy");
        assert_eq!(
            service.with_session(&current, |session, index| (*session, index.copied())),
            Some(("current session", Some("current index")))
        );
        let mut visible = Vec::new();
        assert!(service.publish(&current, "current match", |value| visible.push(value)));
        assert!(service.publish(&current, "current item", |value| visible.push(value)));
        assert_eq!(visible, ["current match", "current item"]);
        assert_eq!(
            service.on_clipboard_timer(&current_timer, now + DEFAULT_EXPIRY, &mut clipboard),
            CleanupOutcome::Attempted(ConditionalClearResult::Cleared)
        );
    }
}

#[test]
fn delayed_second_resume_revokes_the_fresh_session() {
    let mut service = Service::new();
    let mut clipboard = Clipboard::default();
    let old = unlock(&mut service, "session before suspend");
    assert!(service.complete_sync(&old, "index before suspend"));

    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::Suspend, &mut clipboard),
        VaultLifecycleOutcome::Locked(CleanupOutcome::NoPendingWrite)
    );
    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::Resume, &mut clipboard),
        VaultLifecycleOutcome::Locked(CleanupOutcome::NoPendingWrite)
    );
    assert!(service.permit().is_none());
    assert!(old.cancellation().is_cancelled());
    assert!(!service.publish(&old, (), |_| panic!("pre-suspend result published")));
    let fresh = unlock(&mut service, "session after explicit unlock");
    assert_eq!(
        service.with_session(&fresh, |_, index| index.copied()),
        Some(None)
    );
    assert!(service.complete_sync(&fresh, "fresh index"));
    assert_eq!(
        service.with_session(&fresh, |_, index| index.copied()),
        Some(Some("fresh index"))
    );
    assert!(
        service
            .publish_clipboard(&fresh, Instant::now(), "fresh copy", |text| {
                clipboard.write(text)
            })
            .unwrap()
            .unwrap()
            .is_some()
    );

    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::Resume, &mut clipboard),
        VaultLifecycleOutcome::Locked(CleanupOutcome::Attempted(ConditionalClearResult::Cleared))
    );
    assert!(service.permit().is_none());
    assert!(fresh.cancellation().is_cancelled());
    assert!(clipboard.current.is_none());
    assert!(!service.complete_sync(&fresh, "late index"));
    assert!(!service.publish(&fresh, (), |_| panic!("pre-resume result published")));
    let current = unlock(&mut service, "session after second explicit unlock");
    assert_eq!(
        service.with_session(&current, |_, index| index.copied()),
        Some(None)
    );
}

#[test]
fn display_sleep_preserves_authentication_and_the_active_session() {
    let mut service = Service::new();
    let mut clipboard = Clipboard::default();
    let attempt = service.begin_unlock().unwrap();
    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::DisplaySleep, &mut clipboard),
        VaultLifecycleOutcome::Ignored
    );
    assert!(!attempt.cancellation().is_cancelled());
    assert!(service.finish_unlock(attempt, Some("active session")));

    let permit = service.permit().unwrap();
    let now = Instant::now();
    assert!(service.complete_sync(&permit, "active index"));
    let timer = service
        .publish_clipboard(&permit, now, "vault copy", |text| clipboard.write(text))
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::DisplaySleep, &mut clipboard),
        VaultLifecycleOutcome::Ignored
    );
    assert!(!permit.cancellation().is_cancelled());
    assert_eq!(
        service.with_session(&permit, |session, index| (*session, index.copied())),
        Some(("active session", Some("active index")))
    );
    assert_eq!(clipboard.current.unwrap().1, "vault copy");
    assert_eq!(
        service.on_clipboard_timer(&timer, now + DEFAULT_EXPIRY, &mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::Cleared)
    );
}

#[test]
fn timeout_affects_only_its_original_session_and_checks_clipboard_ownership() {
    let mut service = Service::new();
    let mut other = Service::new();
    let mut clipboard = Clipboard::default();
    let foreign = unlock(&mut other, "foreign session");
    let old = unlock(&mut service, "previous session");
    service.lock(&mut clipboard);
    let attempt = service.begin_unlock().unwrap();

    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::Timeout(&old), &mut clipboard),
        VaultLifecycleOutcome::Ignored
    );
    assert!(!attempt.cancellation().is_cancelled());
    assert!(service.finish_unlock(attempt, Some("current session")));

    let current = service.permit().unwrap();
    let now = Instant::now();
    assert!(service.complete_sync(&current, "current index"));
    let timer = service
        .publish_clipboard(&current, now, "same contents", |text| clipboard.write(text))
        .unwrap()
        .unwrap()
        .unwrap();
    let ours = clipboard.current;
    for permit in [&old, &foreign] {
        assert_eq!(
            service.on_native_event(VaultLifecycleEvent::Timeout(permit), &mut clipboard),
            VaultLifecycleOutcome::Ignored
        );
    }
    assert!(!current.cancellation().is_cancelled());
    assert_eq!(clipboard.current, ours);
    assert_eq!(
        service.with_session(&current, |_, index| index.copied()),
        Some(Some("current index"))
    );

    // A separate write with identical contents belongs to the other writer.
    clipboard.write("same contents").unwrap();
    let replacement = clipboard.current;
    assert_ne!(ours, replacement);
    assert_eq!(
        service.on_native_event(VaultLifecycleEvent::Timeout(&current), &mut clipboard),
        VaultLifecycleOutcome::Locked(CleanupOutcome::Attempted(
            ConditionalClearResult::NotCurrent
        ))
    );
    assert!(service.permit().is_none());
    assert!(current.cancellation().is_cancelled());
    assert!(!service.complete_sync(&current, "late index"));
    assert!(!service.publish(&current, (), |_| panic!("late result published")));
    assert_eq!(clipboard.current, replacement);
    assert_eq!(
        service.on_clipboard_timer(&timer, now + DEFAULT_EXPIRY, &mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    let next = unlock(&mut service, "next session");
    assert_eq!(
        service.with_session(&next, |_, index| index.copied()),
        Some(None)
    );
}

#[test]
fn another_service_cannot_authorize_authentication_or_publish_work() {
    let mut service = Service::new();
    let mut other = Service::new();
    let mut clipboard = Clipboard::default();
    let pending = service.begin_unlock().unwrap();
    let foreign = other.begin_unlock().unwrap();
    assert!(!service.finish_unlock(foreign, Some("foreign")));
    assert!(service.finish_unlock(pending, Some("local")));
    other.lock(&mut clipboard);
    let foreign = unlock(&mut other, "other session");
    assert!(
        service
            .with_session(&foreign, |_, _| panic!("foreign session accessed"))
            .is_none()
    );
    assert!(!service.complete_sync(&foreign, "foreign index"));
    assert!(!service.publish(&foreign, (), |_| panic!("foreign result published")));
    assert!(
        service
            .publish_clipboard(&foreign, Instant::now(), "foreign text", |text| clipboard
                .write(text))
            .is_none()
    );
    assert!(clipboard.current.is_none());
    assert!(!foreign.cancellation().is_cancelled());
}

#[test]
fn lock_releases_session_index_and_rejected_completion_values() {
    use std::cell::RefCell;

    struct TrackDrop<'a>(&'static str, &'a RefCell<Vec<&'static str>>);
    impl Drop for TrackDrop<'_> {
        fn drop(&mut self) {
            self.1.borrow_mut().push(self.0);
        }
    }

    let drops = RefCell::new(Vec::new());
    let mut service = VaultService::new();
    let attempt = service.begin_unlock().unwrap();
    assert!(service.finish_unlock(attempt, Some(TrackDrop("session", &drops))));
    let permit = service.permit().unwrap();
    assert!(service.complete_sync(&permit, TrackDrop("index", &drops)));
    assert!(drops.borrow().is_empty());
    service.lock(&mut Clipboard::default());
    assert_eq!(&*drops.borrow(), &["session", "index"]);
    assert!(!service.complete_sync(&permit, TrackDrop("late index", &drops)));
    assert!(
        !service.publish(&permit, TrackDrop("late result", &drops), |_| panic!(
            "stale result published"
        ))
    );
    assert_eq!(
        &*drops.borrow(),
        &["session", "index", "late index", "late result"]
    );
}

#[test]
fn dropping_the_service_cancels_outstanding_work() {
    let mut service = Service::new();
    let signal = service.begin_unlock().unwrap().cancellation();
    drop(service);
    assert!(signal.is_cancelled());

    let mut service = Service::new();
    let signal = unlock(&mut service, "active").cancellation();
    drop(service);
    assert!(signal.is_cancelled());
}
