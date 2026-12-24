//! Fixed real-WebView smoke harness, compiled only in the development feature.

use std::{
    io::{self, Write},
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use super::{DemoState, MAIN_WINDOW_LABEL, allows_shell_document};

const WAITING: u8 = 0;
const STARTED: u8 = 1;
const HIDING: u8 = 2;
const FOCUS_LOST: u8 = 3;
const DONE: u8 = 4;
const FOCUS_EVENT: &str = "demo-smoke-focus-lost";

#[derive(Default)]
pub(super) struct SmokeState(AtomicU8);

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
            let deadline = if cfg!(feature = "native-local-host") {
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
    if window.as_ref().set_focus().is_err() {
        finish(window.app_handle(), false, "webview focus request");
    }
    if window.eval(include_str!("smoke.js")).is_err() {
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
        "DeepHatch native demo smoke: passed" => {
            let passed = window.state::<SmokeState>().0.load(Ordering::Acquire) == FOCUS_LOST;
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
        "DeepHatch native demo smoke: failed reveal" => finish(app, false, "reveal"),
        "DeepHatch native demo smoke: failed lock" => finish(app, false, "lock"),
        "DeepHatch native demo smoke: failed stale access" => finish(app, false, "stale access"),
        "DeepHatch native demo smoke: failed focus loss" => finish(app, false, "focus loss"),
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
