//! Development-only, loopback synthetic Vaultwarden client.
#[cfg(not(debug_assertions))]
compile_error!("The synthetic client is for private debug builds only.");

use deephatch_core::vault_browse::BrowseCollection;
use std::{fs::File, io::Read, os::unix::fs::PermissionsExt};

fn local_file(path: &str, limit: u64, contents: &mut Vec<u8>) -> Option<()> {
    let root = std::env::home_dir()?.join(".local/state/deephatch/vaultwarden-multi");
    let file = root.join(path);
    if file.canonicalize().ok()? != file {
        return None;
    }
    for dir in [root.as_path(), file.parent()?] {
        let metadata = dir.metadata().ok()?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return None;
        }
    }
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o077 != 0 {
        return None;
    }
    File::open(file)
        .ok()?
        .take(limit + 1)
        .read_to_end(contents)
        .ok()?;
    (1..=limit).contains(&(contents.len() as u64)).then_some(())
}

fn unlock(password: &str) -> Option<BrowseCollection> {
    let mut ca = Vec::new();
    local_file("tls/ca.crt", 16384, &mut ca)?;
    #[cfg(feature = "native-live-smoke")]
    let secret = {
        // Smoke-only sentinel. The real password never crosses into JavaScript.
        if password != "local-smoke-request" {
            return None;
        }
        let mut bytes = zeroize::Zeroizing::new(Vec::new());
        local_file("password", 1025, &mut bytes)?;
        bytes
    };
    #[cfg(feature = "native-live-smoke")]
    let password = {
        let text = std::str::from_utf8(&secret).ok()?;
        text.strip_suffix('\n').unwrap_or(text)
    };
    deephatch_synthetic_client::unlock_multi(&ca, password).ok()
}

fn main() {
    // A caught worker panic still runs the process hook first. Never emit
    // arbitrary panic payloads from this private credential-handling build.
    std::panic::set_hook(Box::new(|_| eprintln!("Local vault operation failed.")));
    if deephatch_desktop::run_local(unlock).is_err() {
        eprintln!("The local Vaultwarden window could not start.");
        std::process::exit(1);
    }
}
