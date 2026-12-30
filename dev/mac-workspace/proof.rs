//! Opt-in macOS power evidence. No renderer or platform clipboard.
use deephatch_core::{
    SessionPermit,
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_service::{
        VaultLifecycleEvent as Signal, VaultLifecycleOutcome as Outcome, VaultService,
    },
};
use nsworkspace::{Event, Monitor, NotificationListener};
use objc2_foundation::{NSDate, NSRunLoop};
use std::{
    io::{self, Write},
    process::ExitCode,
    sync::{
        Arc, Weak,
        mpsc::{Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

struct NoClipboard;
impl ConditionalClear<()> for NoClipboard {
    fn clear_if_current(&mut self, _: ()) -> ConditionalClearResult {
        ConditionalClearResult::Unavailable
    }
}

// One independent fixture per delivery, so a wake following suspend must
// revoke real outstanding work even though the prior fixture already locked.
struct Fixture {
    owner: VaultService<(), Arc<()>, ()>,
    permit: SessionPermit,
    index: Weak<()>,
}

impl Fixture {
    fn armed() -> Self {
        let mut owner = VaultService::new();
        let attempt = owner.begin_unlock().unwrap();
        assert!(owner.finish_unlock(attempt, Some(())));
        let permit = owner.permit().unwrap();
        let value = Arc::new(());
        let index = Arc::downgrade(&value);
        assert!(owner.complete_sync(&permit, value));
        Self {
            owner,
            permit,
            index,
        }
    }

    fn check(mut self, signal: Signal<'_>, locks: bool) -> bool {
        let held = self.permit.cancellation();
        let result = self.owner.on_native_event(signal, &mut NoClipboard);
        let mut published = false;
        let accepted = self.owner.publish(&self.permit, (), |_| published = true);
        matches!(
            (result, locks),
            (Outcome::Locked(_), true) | (Outcome::Ignored, false)
        ) && held.is_cancelled() == locks
            && self.owner.permit().is_none() == locks
            && self.index.upgrade().is_none() == locks
            && accepted != locks
            && published != locks
            && self.owner.complete_sync(&self.permit, Arc::new(())) != locks
    }
}

fn collect(
    events: &Receiver<Event>,
    mut pump: impl FnMut() -> bool,
    mut output: impl Write,
) -> io::Result<bool> {
    let start = Instant::now();
    let mut count = 0;
    let mut fixture = Fixture::armed();
    writeln!(
        output,
        "ready fixture=synthetic ui=blocked clipboard=blocked"
    )?;
    output.flush()?;
    loop {
        let more = pump();
        loop {
            let (name, signal, locks) = match events.try_recv() {
                Ok(Event::DidSleep) => ("suspend", Signal::Suspend, true),
                Ok(Event::DidWake) => ("resume", Signal::Resume, true),
                Ok(Event::DidScreenSleep) => ("display-sleep", Signal::DisplaySleep, false),
                Err(TryRecvError::Empty) => break,
                _ => return Err(io::Error::other("unexpected observer state")),
            };
            let ms = start.elapsed().as_millis();
            let ok = fixture.check(signal, locks);
            let result = if ok { "pass" } else { "fail" };
            writeln!(output, "elapsed_ms={ms} event={name} owner_checks={result}")?;
            output.flush()?;
            count += 1;
            if !ok || count >= 64 {
                return Err(io::Error::other("fixture failed or event limit reached"));
            }
            fixture = Fixture::armed();
        }
        if !more {
            return Ok(count > 0);
        }
    }
}

fn observe() -> io::Result<bool> {
    let (monitor, events, _stop) =
        Monitor::new().ok_or_else(|| io::Error::other("monitor unavailable"))?;
    monitor.subscribe(
        NotificationListener::DidSleep
            | NotificationListener::DidWake
            | NotificationListener::DidScreenSleep,
    );
    let run_loop = NSRunLoop::mainRunLoop();
    let start = Instant::now();
    collect(
        &events,
        || {
            run_loop.runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.05));
            start.elapsed() < Duration::from_secs(180)
        },
        io::stdout().lock(),
    )
}

fn main() -> ExitCode {
    if !std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new("--observe")])
    {
        eprintln!("Usage: workspace-proof --observe");
        return ExitCode::from(2);
    }
    match observe() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("blocked: no workspace events");
            ExitCode::from(3)
        }
        Err(_) => {
            eprintln!("incomplete: observer or fixture failure");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn display_then_suspend_and_repeated_wake_check_fresh_permits() {
        let (tx, rx) = mpsc::channel();
        for event in [
            Event::DidScreenSleep,
            Event::DidSleep,
            Event::DidWake,
            Event::DidWake,
        ] {
            tx.send(event).unwrap();
        }
        let mut out = Vec::new();
        assert!(collect(&rx, || false, &mut out).unwrap());
        let text = String::from_utf8(out).unwrap();
        let observed: Vec<_> = text
            .lines()
            .skip(1)
            .map(|line| line.split_once(' ').unwrap().1)
            .collect();
        assert_eq!(
            observed,
            [
                "event=display-sleep owner_checks=pass",
                "event=suspend owner_checks=pass",
                "event=resume owner_checks=pass",
                "event=resume owner_checks=pass"
            ]
        );
    }

    #[test]
    fn silence_is_blocked_and_disconnect_or_unexpected_payload_fails_closed() {
        let (tx, rx) = mpsc::channel();
        let mut out = Vec::new();
        assert!(!collect(&rx, || false, &mut out).unwrap());
        tx.send(Event::DidActivateApplication("private-canary".into()))
            .unwrap();
        assert!(collect(&rx, || false, &mut out).is_err());
        assert!(!String::from_utf8(out).unwrap().contains("private-canary"));
        drop(tx);
        assert!(collect(&rx, || false, io::sink()).is_err());
    }
}
