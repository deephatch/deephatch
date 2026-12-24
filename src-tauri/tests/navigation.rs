use deephatch_desktop::allows_shell_document;
use tauri::Url;

#[test]
fn only_packaged_entry_documents_are_allowed() {
    let origin = if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    for path in ["/", "/index.html"] {
        let local = format!("{origin}{path}");
        assert!(
            allows_shell_document(&Url::parse(&local).unwrap()),
            "{local}"
        );
    }
}

#[test]
fn remote_and_non_entry_documents_are_denied() {
    for blocked in [
        "https://example.invalid/",
        "https://tauri.localhost/",
        "http://tauri.localhost:8080/",
        "http://localhost/",
        "tauri://localhost.example.invalid/",
        "tauri://user@localhost/",
        "tauri://localhost/index.html?alternate=true",
        "tauri://localhost/index.html#injected",
        "tauri://localhost/other.html",
        "file:///index.html",
        "about:blank",
        "data:text/html,example",
    ] {
        assert!(
            !allows_shell_document(&Url::parse(blocked).unwrap()),
            "{blocked}"
        );
    }
}
