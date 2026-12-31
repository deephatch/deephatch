//! Fixed real-WebView smoke harness, compiled only in the development feature.

use std::{
    io::{self, Write},
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{DemoState, MAIN_WINDOW_LABEL, allows_shell_document};

// No benchmark changes in unit tests or when compiling any live client.
pub(super) const BENCHMARK: bool = cfg!(all(
    feature = "native-search-smoke",
    not(test),
    not(feature = "native-local-host")
));
const WAITING: u8 = 0;
const STARTED: u8 = 1;
const HIDING: u8 = 2;
const FOCUS_LOST: u8 = 3;
const DONE: u8 = 4;
const FOCUS_EVENT: &str = "demo-smoke-focus-lost";

#[derive(Default)]
pub(super) struct SmokeState(AtomicU8, AtomicU8);

// Accumulate observations instead of attributing a lock to the most recent
// callback. A single transient blur can trigger both native and renderer locks.
pub(super) const COMMAND: u8 = 1;
pub(super) const FOCUS: u8 = 2;
pub(super) const RESUME: u8 = 4;
pub(super) const DOCUMENT: u8 = 8;

pub(super) fn signal(app: &AppHandle, bit: u8) {
    app.state::<SmokeState>().1.fetch_or(bit, Ordering::AcqRel);
}

pub(super) fn reset_signals(app: &AppHandle) {
    app.state::<SmokeState>().1.store(0, Ordering::Release);
}

fn lock_labels(payload: &str) -> Option<(&'static str, &'static str)> {
    let (stage, signal) = payload.split_once('|')?;
    let stage = [
        "unlock",
        "unlock results",
        "unlock focus",
        "search",
        "filter",
        "reveal",
        "otp",
        "create",
        "structured",
        "copy",
        "delete",
        "import",
        "receipt",
        "edit begin",
        "edit draft",
        "edit save",
        "edit refresh",
        "edit focus",
        "edit reveal",
        "edit cancel",
        "edit generator",
        "idle reopen",
        "stale reopen",
        "stale access",
    ]
    .into_iter()
    .find(|s| *s == stage)?;
    let signal = [
        "timeout",
        "inactive",
        "pause",
        "blur",
        "pagehide",
        "hidden",
        "cancel",
        "unfocused",
        "none",
    ]
    .into_iter()
    .find(|s| *s == signal)?;
    Some((stage, signal))
}

#[test]
fn unexpected_lock_diagnostics_only_accept_known_labels() {
    assert_eq!(lock_labels("receipt|blur"), Some(("receipt", "blur")));
    assert_eq!(lock_labels("receipt|private"), None);
    assert_eq!(lock_labels("edit draft|blur"), Some(("edit draft", "blur")));
    assert_eq!(lock_labels("filter|blur"), Some(("filter", "blur")));
    for payload in [
        "arbitrary|none",
        "copy|arbitrary",
        "copy|none|extra",
        "copy",
    ] {
        assert!(lock_labels(payload).is_none());
    }
}

fn benchmark_timings(payload: &str) -> Option<[u32; 6]> {
    let times = serde_json::from_str::<[u32; 6]>(payload).ok()?;
    times.iter().all(|&us| us <= 60_000_000).then_some(times)
}

#[test]
fn benchmark_report_requires_both_triplets_and_rejects_arbitrary_titles() {
    assert_eq!(benchmark_timings("[0,1,2,3,4,5]"), Some([0, 1, 2, 3, 4, 5]));
    for payload in [
        "[1,2,3]",
        "[1,2,3,4,5,6,7]",
        "[1,2,3,4,-1,6]",
        "[1,2,3,4,5,60000001]",
        "[1,2,3,4,5,1.2]",
        "private",
    ] {
        assert!(benchmark_timings(payload).is_none());
    }
}

impl SmokeState {
    fn transition(&self, from: u8, to: u8) -> bool {
        self.0
            .compare_exchange(from, to, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

pub(super) fn arm_deadline(app: &AppHandle) -> io::Result<()> {
    let app = app.clone();
    std::thread::Builder::new()
        .name("native-demo-smoke-deadline".into())
        .spawn(move || {
            let deadline = if BENCHMARK || cfg!(feature = "native-local-host") {
                60
            } else {
                18
            };
            std::thread::sleep(Duration::from_secs(deadline));
            finish(&app, false, "timeout");
        })?;
    Ok(())
}

pub(super) fn focus(window: &WebviewWindow) {
    if window.set_focus().is_err() {
        finish(window.app_handle(), false, "initial focus");
    }
}

pub(super) fn start(window: &WebviewWindow) {
    if !window.state::<SmokeState>().transition(WAITING, STARTED) {
        return;
    }
    // The setup focus request activates the native window. Focus its WebView
    // after loading so WebKit makes the document its keyboard responder.
    if BENCHMARK && window.set_focus().is_err() {
        finish(window.app_handle(), false, "benchmark window focus");
    }
    if window.as_ref().set_focus().is_err() {
        finish(window.app_handle(), false, "webview focus request");
    }
    let script = if BENCHMARK {
        include_str!("search_smoke.js")
    } else {
        include_str!("smoke.js")
    };
    if window.eval(script).is_err() {
        finish(window.app_handle(), false, "script initialization");
    }
}

pub(super) fn document_title_changed(window: WebviewWindow, title: String) {
    let app = window.app_handle();
    if window.label() != MAIN_WINDOW_LABEL
        || !window.url().is_ok_and(|url| allows_shell_document(&url))
    {
        return;
    }
    if BENCHMARK {
        if let Some(payload) = title.strip_prefix("DeepHatch search smoke: ") {
            let timings = benchmark_timings(payload);
            let locked = app
                .state::<DemoState>()
                .owner
                .lock()
                .is_ok_and(|owner| owner.vault.permit().is_none() && owner.session.is_none());
            if let Some([broad, narrow, absent, ten, one, zero]) = timings {
                println!("Warm IPC p95 (µs) broad={broad} narrow={narrow} absent={absent}");
                println!("Warm render-ready p95 (µs) ten={ten} one={one} zero={zero}");
                finish(app, locked, "benchmark lock");
            } else {
                let stage = [
                    "failed listeners",
                    "failed unlock disabled",
                    "failed document focus",
                    "failed startup frames",
                    "failed ipc",
                    "failed ipc lock",
                    "failed renderer unlock",
                    "failed input",
                    "failed results deadline",
                    "failed results hidden",
                    "failed results locked",
                    "failed results focus",
                    "failed results rejected",
                    "failed results count",
                    "failed layout",
                    "failed keyboard",
                    "failed renderer lock",
                ]
                .into_iter()
                .find(|stage| *stage == payload)
                .unwrap_or("benchmark");
                finish(app, false, stage);
            }
        }
        return;
    }
    if let Some(payload) =
        title.strip_prefix("DeepHatch native demo smoke: failed unexpected lock|")
    {
        let (stage, signal) = lock_labels(payload).unwrap_or(("unknown", "unknown"));
        let bits = app.state::<SmokeState>().1.load(Ordering::Acquire);
        println!(
            "Smoke lock observations: stage={stage} web={signal} command={} focus_lost={} resumed={} document_ended={}",
            bits & COMMAND != 0,
            bits & FOCUS != 0,
            bits & RESUME != 0,
            bits & DOCUMENT != 0
        );
        finish(app, false, "unexpected lock");
        return;
    }
    match title.as_str() {
        "DeepHatch native demo smoke: hide" => {
            if !window.state::<SmokeState>().transition(STARTED, HIDING)
                || !matches!(window.is_focused(), Ok(true))
                || !app
                    .state::<DemoState>()
                    .owner
                    .lock()
                    .is_ok_and(|owner| owner.vault.permit().is_some())
                || window.hide().is_err()
            {
                finish(app, false, "focus transition");
            }
        }
        "DeepHatch native demo smoke: passed"
        | "DeepHatch native demo smoke: archive login passed" => {
            let passed = window.state::<SmokeState>().0.load(Ordering::Acquire) == FOCUS_LOST;
            if passed
                && cfg!(feature = "sample-import-host")
                && title == "DeepHatch native demo smoke: archive login passed"
            {
                println!("DeepHatch native demo smoke: archive verified");
                println!("DeepHatch native demo smoke: login verified");
            }
            finish(app, passed, "native focus loss");
        }
        "DeepHatch native demo smoke: failed required DOM" => finish(app, false, "required DOM"),
        "DeepHatch native demo smoke: failed document focus" => {
            finish(app, false, "document focus");
        }
        "DeepHatch native demo smoke: failed IPC listeners" => finish(app, false, "IPC listeners"),
        "DeepHatch native demo smoke: failed unlock disabled" => {
            finish(app, false, "unlock disabled");
        }
        "DeepHatch native demo smoke: failed initial lock" => finish(app, false, "initial lock"),
        "DeepHatch native demo smoke: failed unlock" => finish(app, false, "unlock"),
        "DeepHatch native demo smoke: failed search" => finish(app, false, "search"),
        "DeepHatch native demo smoke: failed filter" => finish(app, false, "filter"),
        "DeepHatch native demo smoke: failed reveal" => finish(app, false, "reveal"),
        "DeepHatch native demo smoke: failed structured" => finish(app, false, "structured"),
        "DeepHatch native demo smoke: failed create" => finish(app, false, "create"),
        "DeepHatch native demo smoke: failed copy" => finish(app, false, "copy"),
        "DeepHatch native demo smoke: failed delete" => finish(app, false, "delete"),
        "DeepHatch native demo smoke: failed import" => finish(app, false, "import"),
        "DeepHatch native demo smoke: failed receipt" => finish(app, false, "receipt"),
        "DeepHatch native demo smoke: failed otp" => finish(app, false, "otp"),
        "DeepHatch native demo smoke: failed lock" => finish(app, false, "lock"),
        "DeepHatch native demo smoke: failed stale unlock" => finish(app, false, "stale unlock"),
        "DeepHatch native demo smoke: failed stale preview" => finish(app, false, "stale preview"),
        "DeepHatch native demo smoke: failed stale select" => finish(app, false, "stale select"),
        "DeepHatch native demo smoke: failed stale lock" => finish(app, false, "stale lock"),
        "DeepHatch native demo smoke: failed stale access" => finish(app, false, "stale access"),
        "DeepHatch native demo smoke: failed focus loss" => finish(app, false, "focus loss"),
        "DeepHatch native demo smoke: failed edit begin" => finish(app, false, "edit begin"),
        "DeepHatch native demo smoke: failed edit cancel" => finish(app, false, "edit cancel"),
        "DeepHatch native demo smoke: failed edit draft" => finish(app, false, "edit draft"),
        "DeepHatch native demo smoke: failed edit focus" => finish(app, false, "edit focus"),
        "DeepHatch native demo smoke: failed edit generator" => {
            finish(app, false, "edit generator")
        }
        "DeepHatch native demo smoke: failed edit refresh" => finish(app, false, "edit refresh"),
        "DeepHatch native demo smoke: failed edit reveal" => finish(app, false, "edit reveal"),
        "DeepHatch native demo smoke: failed edit save" => finish(app, false, "edit save"),
        "DeepHatch native demo smoke: failed idle reopen" => finish(app, false, "idle reopen"),
        "DeepHatch native demo smoke: failed stale reopen" => finish(app, false, "stale reopen"),
        "DeepHatch native demo smoke: failed unexpected blur" => {
            finish(app, false, "unexpected blur")
        }
        "DeepHatch native demo smoke: failed unexpected lock" => {
            finish(app, false, "unexpected lock")
        }
        "DeepHatch native demo smoke: failed unlock focus" => finish(app, false, "unlock focus"),
        "DeepHatch native demo smoke: failed unlock results" => {
            finish(app, false, "unlock results")
        }
        _ => {}
    }
}

pub(super) fn focus_lost(app: &AppHandle) {
    if app.state::<SmokeState>().transition(HIDING, FOCUS_LOST)
        && (!app
            .state::<DemoState>()
            .owner
            .lock()
            .is_ok_and(|owner| owner.vault.permit().is_none() && owner.session.is_none())
            || app.emit_to(MAIN_WINDOW_LABEL, FOCUS_EVENT, ()).is_err())
    {
        finish(app, false, "native focus loss");
    }
}

fn finish(app: &AppHandle, passed: bool, stage: &'static str) {
    if app.state::<SmokeState>().0.swap(DONE, Ordering::AcqRel) == DONE {
        return;
    }
    if passed {
        println!("DeepHatch native demo smoke: PASS");
    } else {
        println!("DeepHatch native demo smoke: FAIL ({stage})");
    }
    let _ = io::stdout().flush();
    // The smoke-only process exits even if the main event loop stalls.
    std::process::exit(if passed { 0 } else { 1 });
}
