//! Offline-only host. Only this package owns the Win32 listener.
#![cfg(windows)]
use deephatch_core::vault_service::VaultLifecycleEvent;
type Event = VaultLifecycleEvent<'static>;
#[path = "../../src-tauri/src/native_demo/local/win_messages.rs"]
mod messages;
mod observer;
#[allow(unsafe_code)]
mod window;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    deephatch_desktop::run_windows_sample(observer::run)?;
    Ok(())
}
