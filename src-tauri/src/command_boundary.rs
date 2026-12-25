//! Native authorization for a vault item read.

use deephatch_core::{
    SessionPermit,
    vault_browse::{BrowseCollection, BrowseDetail, BrowseSelection, is_valid_item_id},
    vault_service::VaultService,
};
use tauri::{Runtime, Url, Webview};

use crate::{MAIN_WINDOW_LABEL, allows_shell_document};

struct Caller<'a> {
    window_label: &'a str,
    webview_label: &'a str,
    document: Option<&'a Url>,
}

fn is_main_packaged_caller(caller: Caller<'_>) -> bool {
    caller.window_label == MAIN_WINDOW_LABEL
        && caller.webview_label == MAIN_WINDOW_LABEL
        && caller.document.is_some_and(allows_shell_document)
}

#[cfg(feature = "native-demo")]
pub(crate) fn is_main_packaged_webview<R: Runtime>(webview: &Webview<R>) -> bool {
    is_main_packaged_caller(Caller {
        window_label: webview.window().label(),
        webview_label: webview.label(),
        document: webview.url().ok().as_ref(),
    })
}

/// Run a synchronous item read on the serialized native owner.
///
/// Use the invoking WebView supplied by Tauri, the original native session
/// permit, and the selection retained from that session's browse summaries.
/// The opaque item ID is the only command argument. Keep details native and
/// use the original permit and selection to recheck any deferred delivery.
pub fn with_item_read<R: Runtime, S, ClipboardToken, Output>(
    webview: &Webview<R>,
    vault: &VaultService<S, BrowseCollection, ClipboardToken>,
    permit: &SessionPermit,
    selection: &BrowseSelection,
    item_id: &str,
    read: impl FnOnce(BrowseDetail<'_>) -> Output,
) -> Option<Output> {
    let window = webview.window();
    let document = webview.url().ok();
    with_item_from_caller(
        Caller {
            window_label: window.label(),
            webview_label: webview.label(),
            document: document.as_ref(),
        },
        vault,
        permit,
        selection,
        item_id,
        read,
    )
}

fn with_item_from_caller<S, ClipboardToken, Output>(
    caller: Caller<'_>,
    vault: &VaultService<S, BrowseCollection, ClipboardToken>,
    permit: &SessionPermit,
    selection: &BrowseSelection,
    item_id: &str,
    read: impl FnOnce(BrowseDetail<'_>) -> Output,
) -> Option<Output> {
    if !is_main_packaged_caller(caller) || !is_valid_item_id(item_id) {
        return None;
    }

    let mut output = None;
    vault
        .publish_browse_detail(permit, selection, |detail| {
            let (BrowseDetail::SecureNote { id, .. }
            | BrowseDetail::Record { id, .. }
            | BrowseDetail::Unsupported { id, .. }) = &detail;
            if *id == item_id {
                output = Some(read(detail));
            }
        })
        .ok()?;
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use deephatch_core::{
        clipboard_expiry::{ConditionalClear, ConditionalClearResult},
        vault_browse::BrowseItem,
    };

    type TestVault = VaultService<(), BrowseCollection, ()>;

    struct UnavailableClipboard;

    impl ConditionalClear<()> for UnavailableClipboard {
        fn clear_if_current(&mut self, (): ()) -> ConditionalClearResult {
            ConditionalClearResult::Unavailable
        }
    }

    fn unlock(vault: &mut TestVault) -> SessionPermit {
        let attempt = vault.begin_unlock().unwrap();
        assert!(vault.finish_unlock(attempt, Some(())));
        vault.permit().unwrap()
    }

    fn install(vault: &mut TestVault, permit: &SessionPermit, id: &str) -> BrowseSelection {
        let collection = BrowseCollection::try_new(vec![
            BrowseItem::SecureNote {
                id: id.into(),
                title: "Synthetic note".into(),
                notes: "Synthetic detail".into(),
            },
            BrowseItem::SecureNote {
                id: "different-id".into(),
                title: "Other synthetic note".into(),
                notes: "Other synthetic detail".into(),
            },
        ])
        .unwrap();
        assert!(vault.complete_sync(permit, collection));
        let mut selection = None;
        vault
            .publish_browse_summaries(permit, |summaries| {
                selection = summaries
                    .iter()
                    .find(|summary| summary.id == id)
                    .map(|summary| summary.selection.clone());
            })
            .unwrap();
        selection.unwrap()
    }

    fn local_document() -> Url {
        let origin = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        Url::parse(&format!("{origin}/index.html")).unwrap()
    }

    fn local_caller(document: &Url) -> Caller<'_> {
        Caller {
            window_label: "main",
            webview_label: "main",
            document: Some(document),
        }
    }

    #[test]
    fn only_the_main_webview_on_the_packaged_document_can_read() {
        let document = local_document();
        let mut vault = TestVault::new();
        let permit = unlock(&mut vault);
        let id = "synthetic-note-south";
        let selection = install(&mut vault, &permit, id);

        let read = with_item_from_caller(
            local_caller(&document),
            &vault,
            &permit,
            &selection,
            id,
            |detail| match detail {
                BrowseDetail::SecureNote { notes, .. } => notes.to_owned(),
                BrowseDetail::Record { .. } | BrowseDetail::Unsupported { .. } => {
                    panic!("expected a Secure Note")
                }
            },
        );
        assert_eq!(read.as_deref(), Some("Synthetic detail"));

        let remote = Url::parse("https://example.invalid/index.html").unwrap();
        let mut other_document = document.clone();
        other_document.set_path("/other.html");
        for caller in [
            Caller {
                window_label: "quick-access",
                ..local_caller(&document)
            },
            Caller {
                webview_label: "other",
                ..local_caller(&document)
            },
            Caller {
                document: Some(&remote),
                ..local_caller(&document)
            },
            Caller {
                document: Some(&other_document),
                ..local_caller(&document)
            },
            Caller {
                document: None,
                ..local_caller(&document)
            },
        ] {
            assert!(
                with_item_from_caller(caller, &vault, &permit, &selection, id, |_| {
                    panic!("unauthorized caller received details");
                })
                .is_none()
            );
        }
    }

    #[test]
    fn session_and_collection_identity_must_both_still_match() {
        let document = local_document();
        let mut vault = TestVault::new();
        let first = unlock(&mut vault);
        let id = "valid-id";
        let previous_collection = install(&mut vault, &first, id);
        let first_selection = install(&mut vault, &first, id);

        let mut other = TestVault::new();
        let foreign = unlock(&mut other);
        let denied = |vault: &TestVault, permit: &SessionPermit, selection: &BrowseSelection| {
            assert!(
                with_item_from_caller(
                    local_caller(&document),
                    vault,
                    permit,
                    selection,
                    id,
                    |_| panic!("stale or foreign caller received details"),
                )
                .is_none()
            );
        };

        denied(&vault, &foreign, &first_selection);
        denied(&vault, &first, &previous_collection);
        vault.lock(&mut UnavailableClipboard);
        denied(&vault, &first, &first_selection);
        let current = unlock(&mut vault);
        let current_selection = install(&mut vault, &current, id);
        denied(&vault, &first, &current_selection);
        denied(&vault, &current, &first_selection);

        assert_eq!(
            with_item_from_caller(
                local_caller(&document),
                &vault,
                &current,
                &current_selection,
                id,
                |_| (),
            ),
            Some(()),
        );
    }

    #[test]
    fn item_ids_must_be_valid_and_match_the_original_selection() {
        let document = local_document();
        let mut vault = TestVault::new();
        let permit = unlock(&mut vault);
        let selection = install(&mut vault, &permit, "MiXeD-ID");
        let too_long = "é".repeat(65);
        for invalid in [
            "",
            "note id",
            "note\u{0085}id",
            "note\0id",
            &too_long,
            "mixed-id",
            "different-id",
        ] {
            assert!(
                with_item_from_caller(
                    local_caller(&document),
                    &vault,
                    &permit,
                    &selection,
                    invalid,
                    |_| panic!("mismatched or invalid item ID received details"),
                )
                .is_none()
            );
        }

        let max_length = "é".repeat(64);
        for id in ["MiXeD-ID", &max_length] {
            let selection = install(&mut vault, &permit, id);
            assert_eq!(
                with_item_from_caller(
                    local_caller(&document),
                    &vault,
                    &permit,
                    &selection,
                    id,
                    |_| (),
                ),
                Some(()),
            );
        }
    }
}
