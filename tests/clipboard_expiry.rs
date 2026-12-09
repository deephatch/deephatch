use std::time::{Duration, Instant};

use deephatch_core::clipboard_expiry::{
    CleanupOutcome, ClipboardExpiry, ConditionalClear, ConditionalClearResult,
};

#[derive(Default)]
struct FakeClipboard {
    current: Option<(u64, &'static str)>,
    intervening_write: Option<(u64, &'static str)>,
    unavailable: bool,
    attempts: Vec<u64>,
}

impl ConditionalClear<u64> for FakeClipboard {
    fn clear_if_current(&mut self, expected: u64) -> ConditionalClearResult {
        self.attempts.push(expected);
        if let Some(write) = self.intervening_write.take() {
            self.current = Some(write);
        }
        if self.unavailable {
            return ConditionalClearResult::Unavailable;
        }
        if self.current.map(|(owner, _)| owner) != Some(expected) {
            return ConditionalClearResult::NotCurrent;
        }
        self.current = None;
        ConditionalClearResult::Cleared
    }
}

#[test]
fn default_timer_expires_once_at_twenty_seconds() {
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::default();
    let timer = expiry.record_write(now, Some(1)).unwrap();
    let due = now + Duration::from_secs(20);
    let mut clipboard = FakeClipboard {
        current: Some((1, "synthetic")),
        ..FakeClipboard::default()
    };
    assert_eq!(timer.deadline(), due);
    assert_eq!(
        expiry.on_timer(&timer, due - Duration::from_nanos(1), &mut clipboard),
        CleanupOutcome::NotDue
    );
    assert!(clipboard.attempts.is_empty());
    assert_eq!(
        expiry.on_timer(&timer, due, &mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::Cleared)
    );
    assert_eq!(clipboard.current, None);
    assert_eq!(
        expiry.on_timer(&timer, due, &mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert_eq!(clipboard.attempts, [1]);
}

#[test]
fn configured_duration_changes_the_deadline() {
    let now = Instant::now();
    let duration = Duration::from_secs(3);
    let mut expiry = ClipboardExpiry::new(duration);
    assert_eq!(
        expiry.record_write(now, Some(1)).unwrap().deadline(),
        now + duration
    );
}

#[test]
fn external_copy_of_identical_contents_is_not_cleared() {
    let mut expiry = ClipboardExpiry::default();
    let mut clipboard = FakeClipboard {
        current: Some((1, "same synthetic string")),
        ..FakeClipboard::default()
    };
    let timer = expiry.record_write(Instant::now(), Some(1)).unwrap();
    clipboard.current = Some((2, "same synthetic string"));
    assert_eq!(
        expiry.on_timer(&timer, timer.deadline(), &mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::NotCurrent)
    );
    assert_eq!(clipboard.current, Some((2, "same synthetic string")));
    assert_eq!(clipboard.attempts, [1]);
}

#[test]
fn late_timer_cannot_clear_a_newer_write_even_with_same_token_and_deadline() {
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::default();
    let old = expiry.record_write(now, Some(1)).unwrap();
    let new = expiry
        .record_write(now, Some(1)) // Deliberately reuse both the OS token and deadline.
        .unwrap();
    let mut clipboard = FakeClipboard {
        current: Some((1, "second synthetic write")),
        ..FakeClipboard::default()
    };
    assert_eq!(
        expiry.on_timer(&old, new.deadline(), &mut clipboard),
        CleanupOutcome::StaleTimer
    );
    assert_eq!(clipboard.current, Some((1, "second synthetic write")));
    assert!(clipboard.attempts.is_empty());
    assert_eq!(
        expiry.on_timer(&new, new.deadline(), &mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::Cleared)
    );
}

#[test]
fn timer_from_another_controller_cannot_clear_my_write() {
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::default();
    let mut another = ClipboardExpiry::default();
    let own = expiry.record_write(now, Some(1)).unwrap();
    let foreign = another.record_write(now, Some(1)).unwrap();
    let mut clipboard = FakeClipboard::default();
    assert_eq!(
        expiry.on_timer(&foreign, own.deadline(), &mut clipboard),
        CleanupOutcome::StaleTimer
    );
    assert!(clipboard.attempts.is_empty());
}

#[test]
fn lock_or_suspend_clears_before_expiry_and_retires_the_timer() {
    let mut expiry = ClipboardExpiry::default();
    let timer = expiry.record_write(Instant::now(), Some(1)).unwrap();
    let mut clipboard = FakeClipboard {
        current: Some((1, "synthetic")),
        ..FakeClipboard::default()
    };
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::Cleared)
    );
    assert_eq!(clipboard.current, None);
    assert_eq!(
        expiry.on_timer(&timer, timer.deadline(), &mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert_eq!(clipboard.attempts, [1]);
}

#[test]
fn cleanup_preserves_the_copy_that_wins_the_race_at_the_backend_boundary() {
    let mut expiry = ClipboardExpiry::default();
    let _timer = expiry.record_write(Instant::now(), Some(1)).unwrap();
    let mut clipboard = FakeClipboard {
        current: Some((1, "owned")),
        intervening_write: Some((2, "external write before conditional clear")),
        ..FakeClipboard::default()
    };
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::NotCurrent)
    );
    assert_eq!(
        clipboard.current,
        Some((2, "external write before conditional clear"))
    );
    assert_eq!(clipboard.attempts, [1]);
}

#[test]
fn unavailable_backend_does_not_fall_back_or_retry_an_uncertain_clear() {
    let mut expiry = ClipboardExpiry::default();
    let timer = expiry.record_write(Instant::now(), Some(1)).unwrap();
    let mut clipboard = FakeClipboard {
        current: Some((1, "synthetic")),
        unavailable: true,
        ..FakeClipboard::default()
    };
    assert_eq!(
        expiry.on_timer(&timer, timer.deadline(), &mut clipboard),
        CleanupOutcome::Attempted(ConditionalClearResult::Unavailable)
    );
    clipboard.unavailable = false;
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert_eq!(clipboard.current, Some((1, "synthetic")));
    assert_eq!(clipboard.attempts, [1]);
}

#[test]
fn write_without_verified_ownership_disarms_the_previous_timer() {
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::default();
    let timer = expiry.record_write(now, Some(1)).unwrap();
    assert!(expiry.record_write(now, None).is_none());
    let mut clipboard = FakeClipboard::default();
    assert_eq!(
        expiry.on_timer(&timer, timer.deadline(), &mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert!(clipboard.attempts.is_empty());
}

#[test]
fn deadline_overflow_cannot_authorize_cleanup() {
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::new(Duration::MAX);
    assert!(expiry.record_write(now, Some(1)).is_none());
    let mut clipboard = FakeClipboard::default();
    assert_eq!(
        expiry.on_lock_or_suspend(&mut clipboard),
        CleanupOutcome::NoPendingWrite
    );
    assert!(clipboard.attempts.is_empty());
}
