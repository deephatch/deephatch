//! Standalone hosted test. The product has no clipboard backend.
#![forbid(unsafe_code)]

#[path = "../../src/clipboard_expiry.rs"]
mod policy;

use policy::{CleanupOutcome::*, ClipboardExpiry, ConditionalClear, ConditionalClearResult::*};
use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, Instant},
};

struct Worker {
    process: Child,
    replies: BufReader<ChildStdout>,
}

impl Worker {
    fn request(&mut self, operation: &str) -> String {
        let stdin = self.process.stdin.as_mut().unwrap();
        writeln!(stdin, "{operation}").unwrap();
        stdin.flush().unwrap();
        let mut reply = String::new();
        assert!(self.replies.read_line(&mut reply).unwrap() > 0);
        reply.trim().to_owned()
    }

    fn write(&mut self, previous: u32) -> u32 {
        let sequence = self.request(&format!("write {previous}")).parse().unwrap();
        assert_ne!(sequence, 0);
        assert_ne!(sequence, previous);
        sequence
    }
}

impl ConditionalClear<u32> for Worker {
    fn clear_if_current(&mut self, expected: u32) -> policy::ConditionalClearResult {
        match self.request(&format!("clear {expected}")).as_str() {
            "cleared" => Cleared,
            "changed" => NotCurrent,
            "busy" => Unavailable,
            _ => panic!("unexpected clipboard probe result"),
        }
    }
}

fn main() {
    let mut process = Command::new("python")
        .args(["-I", "-B", "dev/clipboard/win32_probe.py"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let replies = BufReader::new(process.stdout.take().unwrap());
    let mut board = Worker { process, replies };
    let now = Instant::now();
    let mut expiry = ClipboardExpiry::default();

    let first = board.write(0);
    let old = expiry.record_write(now, Some(first)).unwrap();
    let second = board.write(first);
    let current = expiry.record_write(now, Some(second)).unwrap();
    let due = current.deadline();
    assert_eq!(due.duration_since(now), Duration::from_secs(20));
    assert_eq!(expiry.on_timer(&old, due, &mut board), StaleTimer);
    assert_eq!(expiry.on_timer(&current, now, &mut board), NotDue);
    assert_eq!(board.clear_if_current(first), NotCurrent);
    assert_eq!(board.clear_if_current(0), Unavailable);
    assert_eq!(
        expiry.on_timer(&current, due, &mut board),
        Attempted(Cleared)
    );
    assert_eq!(expiry.on_timer(&current, due, &mut board), NoPendingWrite);

    // A simultaneous open must retire the lock cleanup without a fallback.
    let third = board.write(0);
    let busy = expiry.record_write(now, Some(third)).unwrap();
    assert_eq!(board.request("hold"), "holding");
    assert_eq!(
        expiry.on_lock_or_suspend(&mut board),
        Attempted(Unavailable)
    );
    assert_eq!(board.request("release"), "released");
    assert_eq!(expiry.on_timer(&busy, due, &mut board), NoPendingWrite);

    let fourth = board.write(third);
    let _immediate = expiry.record_write(now, Some(fourth)).unwrap();
    assert_eq!(expiry.on_lock_or_suspend(&mut board), Attempted(Cleared));

    // Another process republishes identical eager bytes and all privacy hints.
    let last = board.write(0);
    let _changed = expiry.record_write(now, Some(last)).unwrap();
    assert_eq!(board.request(&format!("replace {last}")), "replaced");
    assert_eq!(expiry.on_lock_or_suspend(&mut board), Attempted(NotCurrent));
    assert_eq!(board.request("verify-replacement"), "intact");
    drop(board.process.stdin.take());
    assert!(board.process.wait().unwrap().success());
    println!("PASS: hosted Win32 ownership, contention, expiry and simulated revocation");
}
