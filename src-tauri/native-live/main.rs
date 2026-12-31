//! Development-only, loopback synthetic Vaultwarden client.
#[cfg(not(debug_assertions))]
compile_error!("The synthetic client is for private debug builds only.");

use deephatch_core::vault_browse::BrowseCollection;
mod local {
    include!("../../crates/synthetic-client/support/fixture.rs");
    #[cfg(feature = "native-live-smoke")]
    include!("../../crates/synthetic-client/support/smoke_password.rs");
}

fn unlock(password: &str) -> Option<BrowseCollection> {
    let fixture = local::Fixture::open()?;
    let ca = fixture.ca()?;
    #[cfg(feature = "native-live-smoke")]
    let secret = {
        // Smoke-only sentinel. The real password never crosses into JavaScript.
        if password != "local-smoke-request" {
            return None;
        }
        fixture.password()?
    };
    #[cfg(feature = "native-live-smoke")]
    let password = {
        let text = std::str::from_utf8(&secret).ok()?;
        text.strip_suffix('\n').unwrap_or(text)
    };
    #[cfg(feature = "synthetic-logins")]
    use deephatch_synthetic_client::unlock_login_fixture as open;
    #[cfg(not(feature = "synthetic-logins"))]
    use deephatch_synthetic_client::unlock_multi as open;
    open(&ca, password).ok()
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
