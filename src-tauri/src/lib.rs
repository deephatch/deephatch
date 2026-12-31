//! Native host for the locked DeepHatch preview.

pub mod command_boundary;
#[cfg(all(windows, feature = "win-observer-host"))]
pub use native_demo::run_windows_sample;

#[cfg(feature = "native-demo")]
mod native_demo;
#[cfg(all(
    feature = "sample-import-host",
    not(any(feature = "native-local-host", feature = "native-search-smoke"))
))]
pub use native_demo::imports::{
    ArchiveApproval, GuideCategory, GuideCheck, GuideExample, ImportBackend, ImportGuide,
    ImportItem, ImportRow, ImportSource, run_sample_import,
};
#[cfg(all(
    feature = "sample-otp-host",
    not(any(feature = "native-local-host", feature = "native-search-smoke"))
))]
pub use native_demo::otp::run_sample_otp;
#[cfg(feature = "native-demo")]
pub use native_demo::run;
#[cfg(feature = "native-local-host")]
pub use native_demo::run_local;

#[cfg(not(feature = "native-demo"))]
use deephatch_core::{vault_browse::BrowseCollection, vault_service::VaultService};
use tauri::Url;
#[cfg(not(feature = "native-demo"))]
use tauri::{Manager, WebviewWindowBuilder, webview::NewWindowResponse};

const MAIN_WINDOW_LABEL: &str = "main";
#[cfg(not(feature = "native-demo"))]
type PreviewVault = VaultService<(), BrowseCollection, ()>;

#[cfg(all(feature = "shell-smoke", not(feature = "native-demo")))]
const SMOKE_TARGET: &str = "https://deephatch-shell-test.invalid/denied";

/// Only the platform's packaged application entry document may navigate.
pub fn allows_shell_document(url: &Url) -> bool {
    let (scheme, host) = if cfg!(windows) {
        ("http", "tauri.localhost")
    } else {
        ("tauri", "localhost")
    };
    url.scheme() == scheme
        && url.host_str() == Some(host)
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && matches!(url.path(), "/" | "/index.html")
}

/// Creates the UI-only shell. No app commands, plugins, or vault operations are exposed.
#[cfg(not(feature = "native-demo"))]
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .manage(PreviewVault::new())
        .setup(|app| {
            if app.state::<PreviewVault>().permit().is_some() {
                return Err("desktop preview must start locked".into());
            }
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW_LABEL && !window.create)
                .ok_or("missing guarded main window configuration")?;
            let builder = WebviewWindowBuilder::from_config(app, config)?
                .on_navigation(|url| {
                    let allowed = allows_shell_document(url);
                    #[cfg(feature = "shell-smoke")]
                    if !allowed && url.as_str() == SMOKE_TARGET {
                        println!("DeepHatch smoke: packaged UI locked, unknown IPC rejected, external navigation denied");
                    }
                    allowed
                })
                .on_new_window(|_, _| NewWindowResponse::Deny);
            #[cfg(feature = "shell-smoke")]
            let builder = builder
                .focused(false)
                .on_document_title_changed(|_, title| {
                    // Only fixed test markers are relayed, never arbitrary page text.
                    if matches!(
                        title.as_str(),
                        "DeepHatch smoke: UI readiness timed out"
                            | "DeepHatch smoke: locked UI assertions failed"
                            | "DeepHatch smoke: IPC probe unavailable"
                            | "DeepHatch smoke: IPC probe could not run"
                            | "DeepHatch smoke: IPC unexpectedly succeeded"
                            | "DeepHatch smoke: requesting navigation denial"
                    ) {
                        println!("{title}");
                    }
                })
                .on_page_load(|window, payload| {
                    use tauri::webview::PageLoadEvent;
                    if matches!(payload.event(), PageLoadEvent::Finished)
                        && allows_shell_document(payload.url())
                    {
                        let probe = include_str!("shell_smoke.js");
                        if window.eval(format!("({probe})(\"{SMOKE_TARGET}\");")).is_err() {
                            eprintln!("DeepHatch smoke: could not evaluate the WebView probe");
                        }
                    }
                });
            builder.build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
}
