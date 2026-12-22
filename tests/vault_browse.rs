use deephatch_core::{
    SessionPermit,
    clipboard_expiry::{ConditionalClear, ConditionalClearResult},
    vault_browse::{
        BrowseCollection, BrowseDetail, BrowseError, BrowseInputError, BrowseItem, BrowseItemKind,
        BrowseSelection, BrowseSummary, TitleSearchError, UnsupportedItemKind,
    },
    vault_service::VaultService,
};

type Service = VaultService<(), BrowseCollection, ()>;

struct Clipboard;

impl ConditionalClear<()> for Clipboard {
    fn clear_if_current(&mut self, _expected: ()) -> ConditionalClearResult {
        panic!("browsing must never create clipboard ownership");
    }
}

fn unlock(service: &mut Service) -> SessionPermit {
    let attempt = service.begin_unlock().unwrap();
    assert!(service.finish_unlock(attempt, Some(())));
    service.permit().unwrap()
}

fn note(id: &str, title: &str, notes: &str) -> BrowseItem {
    BrowseItem::SecureNote {
        id: id.into(),
        title: title.into(),
        notes: notes.into(),
    }
}

// Mirrors the unsorted synthetic items in the #22 fixture.
fn fixture_collection() -> BrowseCollection {
    BrowseCollection::try_new(vec![
        note(
            "synthetic-note-south",
            "Shared title",
            "Synthetic detail for the south note.",
        ),
        BrowseItem::Unsupported {
            id: "synthetic-card".into(),
            title: "Sample card".into(),
            kind: UnsupportedItemKind::Card,
        },
        note(
            "synthetic-note-unicode",
            "Café 東京 🐣",
            "Synthetic Unicode detail. Mañana, 東京, 🐣.",
        ),
        note(
            "synthetic-note-north",
            "Shared title",
            "Synthetic detail for the north note.",
        ),
        BrowseItem::Unsupported {
            id: "synthetic-identity".into(),
            title: "Sample identity".into(),
            kind: UnsupportedItemKind::Identity,
        },
    ])
    .unwrap()
}

fn choose(service: &Service, permit: &SessionPermit, id: &str) -> BrowseSelection {
    let mut selection = None;
    service
        .publish_browse_summaries(permit, |summaries| {
            selection = summaries
                .iter()
                .find(|summary| summary.id == id)
                .map(|summary| summary.selection.clone());
        })
        .unwrap();
    selection.expect("visible item")
}

#[test]
fn summaries_publish_only_ordered_identity_title_type_and_selection() {
    use BrowseItemKind::{SecureNote, Unsupported};

    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));

    let mut displayed = false;
    service
        .publish_browse_summaries(&permit, |summaries| {
            let rows: Vec<_> = summaries
                .iter()
                .map(
                    |BrowseSummary {
                         id,
                         title,
                         kind,
                         selection: _,
                     }| (*id, *title, *kind),
                )
                .collect();
            assert_eq!(
                rows,
                [
                    (
                        "synthetic-card",
                        "Sample card",
                        Unsupported(UnsupportedItemKind::Card)
                    ),
                    (
                        "synthetic-identity",
                        "Sample identity",
                        Unsupported(UnsupportedItemKind::Identity)
                    ),
                    ("synthetic-note-north", "Shared title", SecureNote),
                    ("synthetic-note-south", "Shared title", SecureNote),
                    ("synthetic-note-unicode", "Café 東京 🐣", SecureNote),
                ]
            );
            displayed = true;
        })
        .unwrap();
    assert!(displayed);
}

#[test]
fn detail_uses_selection_identity_for_equal_titles_and_preserves_unicode() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));

    for (id, title, notes) in [
        (
            "synthetic-note-north",
            "Shared title",
            "Synthetic detail for the north note.",
        ),
        (
            "synthetic-note-south",
            "Shared title",
            "Synthetic detail for the south note.",
        ),
        (
            "synthetic-note-unicode",
            "Café 東京 🐣",
            "Synthetic Unicode detail. Mañana, 東京, 🐣.",
        ),
    ] {
        let selection = choose(&service, &permit, id);
        let mut displayed = false;
        service
            .publish_browse_detail(&permit, &selection, |detail| {
                let BrowseDetail::SecureNote {
                    id: selected_id,
                    title: selected_title,
                    notes: selected_notes,
                } = detail
                else {
                    panic!("expected a Secure Note");
                };
                assert_eq!(
                    (selected_id, selected_title, selected_notes),
                    (id, title, notes)
                );
                displayed = true;
            })
            .unwrap();
        assert!(displayed);
    }
}

#[test]
fn unsupported_detail_is_explicit_and_carries_no_payload() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));

    for (id, title, kind) in [
        ("synthetic-card", "Sample card", UnsupportedItemKind::Card),
        (
            "synthetic-identity",
            "Sample identity",
            UnsupportedItemKind::Identity,
        ),
    ] {
        let selection = choose(&service, &permit, id);
        let mut displayed = false;
        service
            .publish_browse_detail(&permit, &selection, |detail| {
                let BrowseDetail::Unsupported {
                    id: selected_id,
                    title: selected_title,
                    kind: selected_kind,
                } = detail
                else {
                    panic!("expected an explicitly unsupported item");
                };
                assert_eq!(
                    (selected_id, selected_title, selected_kind),
                    (id, title, kind)
                );
                displayed = true;
            })
            .unwrap();
        assert!(displayed);
    }
}

#[test]
fn an_empty_collection_is_distinct_from_a_pending_sync() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert_eq!(
        service.publish_browse_summaries(&permit, |_| panic!("collection not ready")),
        Err(BrowseError::CollectionUnavailable)
    );
    assert!(service.complete_sync(&permit, BrowseCollection::try_new(Vec::new()).unwrap()));

    let mut displayed = false;
    service
        .publish_browse_summaries(&permit, |summaries| {
            assert!(summaries.is_empty());
            displayed = true;
        })
        .unwrap();
    assert!(displayed);
}

#[test]
fn duplicate_ids_across_types_and_ambiguous_ids_reject_whole_collections() {
    assert_eq!(
        BrowseCollection::try_new(vec![
            note("shared-id", "First", ""),
            note("another-id", "Another", ""),
            BrowseItem::Unsupported {
                id: "shared-id".into(),
                title: "Second".into(),
                kind: UnsupportedItemKind::Card,
            },
        ])
        .err(),
        Some(BrowseInputError::DuplicateItemId)
    );
    for id in [
        "",
        " ",
        " leading",
        "trailing ",
        "two words",
        "a\u{00A0}b",
        "a\n",
        "a\0",
        "a\u{0085}b",
    ] {
        assert_eq!(
            BrowseCollection::try_new(vec![note(id, "Title", "")]).err(),
            Some(BrowseInputError::InvalidItemId),
        );
    }
}

#[test]
fn collection_ids_are_bounded_in_utf8_bytes() {
    for id in ["a".repeat(128), "é".repeat(64)] {
        assert_eq!(id.len(), 128);
        assert!(BrowseCollection::try_new(vec![note(&id, "Title", "")]).is_ok());
    }

    for id in ["a".repeat(129), format!("a{}", "é".repeat(64))] {
        assert_eq!(id.len(), 129);
        assert_eq!(
            BrowseCollection::try_new(vec![note(&id, "Title", "")]).err(),
            Some(BrowseInputError::InvalidItemId),
        );
    }
}

#[test]
fn lock_and_suspend_reject_old_requests_and_old_selection_after_reunlock() {
    for transition in [Service::lock, Service::suspend] {
        let mut service = Service::new();
        let previous = unlock(&mut service);
        assert!(service.complete_sync(&previous, fixture_collection()));
        let selection = choose(&service, &previous, "synthetic-note-north");

        transition(&mut service, &mut Clipboard);
        assert!(previous.cancellation().is_cancelled());
        assert!(service.permit().is_none());
        assert_eq!(
            service.publish_browse_summaries(&previous, |_| panic!("locked list published")),
            Err(BrowseError::StaleSession)
        );
        assert_eq!(
            service.publish_browse_detail(&previous, &selection, |_| panic!(
                "locked detail published"
            )),
            Err(BrowseError::StaleSession)
        );

        let current = unlock(&mut service);
        assert!(service.complete_sync(&current, fixture_collection()));
        assert!(!service.complete_sync(&previous, BrowseCollection::try_new(Vec::new()).unwrap()));
        assert_eq!(
            service.publish_browse_summaries(&previous, |_| panic!("stale list published")),
            Err(BrowseError::StaleSession)
        );
        assert_eq!(
            service
                .publish_browse_detail(&previous, &selection, |_| panic!("stale detail published")),
            Err(BrowseError::StaleSession)
        );
        assert_eq!(
            service.publish_browse_detail(&current, &selection, |_| panic!(
                "stale selection published"
            )),
            Err(BrowseError::StaleSelection)
        );
        let current_selection = choose(&service, &current, "synthetic-note-north");
        service
            .publish_browse_detail(&current, &current_selection, |detail| {
                assert!(matches!(
                    detail,
                    BrowseDetail::SecureNote {
                        id: "synthetic-note-north",
                        ..
                    }
                ));
            })
            .unwrap();
    }
}

#[test]
fn selection_is_rejected_after_replacement_or_by_another_service() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));
    let selection = choose(&service, &permit, "synthetic-note-north");

    let mut other = Service::new();
    let other_permit = unlock(&mut other);
    assert!(other.complete_sync(&other_permit, fixture_collection()));
    assert_eq!(
        other.publish_browse_summaries(&permit, |_| panic!("foreign list published")),
        Err(BrowseError::StaleSession)
    );
    assert_eq!(
        other.publish_browse_detail(&other_permit, &selection, |_| panic!(
            "foreign selection published"
        )),
        Err(BrowseError::StaleSelection)
    );

    assert!(service.complete_sync(&permit, fixture_collection()));
    assert_eq!(
        service.publish_browse_detail(&permit, &selection, |_| panic!(
            "replaced selection published"
        )),
        Err(BrowseError::StaleSelection)
    );
}

#[test]
fn title_search_keeps_duplicate_titles_selectable_and_matches_unicode() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));
    let request = service.begin_title_search(&permit).unwrap();

    let mut selections = Vec::new();
    service
        .publish_title_search(&request, "  SHARED title ", 0, |results| {
            assert!(!results.has_more);
            for row in results.matches {
                assert_eq!(row.title, "Shared title");
                selections.push((row.id.to_owned(), row.selection.clone()));
            }
        })
        .unwrap();
    assert_eq!(
        selections
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        ["synthetic-note-north", "synthetic-note-south"]
    );
    for (expected_id, selection) in selections {
        service
            .publish_browse_detail(&permit, &selection, |detail| {
                assert!(matches!(detail, BrowseDetail::SecureNote { id, .. } if id == expected_id));
            })
            .unwrap();
    }

    for (query, expected_id, expected_title) in [
        ("CAFÉ 東", "synthetic-note-unicode", "Café 東京 🐣"),
        ("🐣", "synthetic-note-unicode", "Café 東京 🐣"),
        ("CAR", "synthetic-card", "Sample card"),
    ] {
        service
            .publish_title_search(&request, query, 0, |results| {
                assert_eq!(results.matches.len(), 1);
                assert_eq!(results.matches[0].id, expected_id);
                assert_eq!(results.matches[0].title, expected_title);
                assert!(!results.has_more);
            })
            .unwrap();
    }
}

#[test]
fn title_search_publishes_empty_results_and_ignores_ids_and_notes() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(matches!(
        service.begin_title_search(&permit),
        Err(TitleSearchError::CollectionUnavailable)
    ));
    assert!(service.complete_sync(&permit, fixture_collection()));
    let request = service.begin_title_search(&permit).unwrap();

    for query in [
        "",
        " \t\u{00a0}",
        "no match",
        "synthetic-card",
        "Mañana",
        "cafe",
    ] {
        let mut published = false;
        service
            .publish_title_search(&request, query, 0, |results| {
                assert!(results.matches.is_empty());
                assert!(!results.has_more);
                published = true;
            })
            .unwrap();
        assert!(published);
    }

    assert!(service.complete_sync(&permit, BrowseCollection::try_new(Vec::new()).unwrap()));
    let request = service.begin_title_search(&permit).unwrap();
    service
        .publish_title_search(&request, "card", 0, |results| {
            assert!(results.matches.is_empty());
            assert!(!results.has_more);
        })
        .unwrap();
}

#[test]
fn title_search_bounds_queries_and_results() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    let exact_query = "é".repeat(128);
    let mut items: Vec<_> = (1..=101)
        .rev()
        .map(|n| note(&format!("item-{n:03}"), "Repeated title", ""))
        .collect();
    items.push(note("exact-query", &exact_query, ""));
    assert!(service.complete_sync(&permit, BrowseCollection::try_new(items).unwrap()));
    let request = service.begin_title_search(&permit).unwrap();

    service
        .publish_title_search(&request, "repeated", 0, |results| {
            assert_eq!(results.matches.len(), 100);
            assert_eq!(results.matches.first().unwrap().id, "item-001");
            assert_eq!(results.matches.last().unwrap().id, "item-100");
            assert!(results.has_more);
        })
        .unwrap();
    service
        .publish_title_search(&request, "repeated", 100, |results| {
            assert_eq!(results.matches.len(), 1);
            assert_eq!(results.matches[0].id, "item-101");
            assert!(!results.has_more);
        })
        .unwrap();
    service
        .publish_title_search(&request, "repeated", usize::MAX, |results| {
            assert!(results.matches.is_empty());
            assert!(!results.has_more);
        })
        .unwrap();
    service
        .publish_title_search(&request, &exact_query, 0, |results| {
            assert_eq!(results.matches.len(), 1);
            assert_eq!(results.matches[0].id, "exact-query");
        })
        .unwrap();
    assert_eq!(
        service.publish_title_search(&request, &format!("{exact_query} "), 0, |_| panic!(
            "oversized query published"
        )),
        Err(TitleSearchError::QueryTooLong)
    );
}

#[test]
fn delayed_title_search_requires_the_original_session_and_collection() {
    for transition in [Service::lock, Service::suspend] {
        let mut service = Service::new();
        let permit = unlock(&mut service);
        assert!(service.complete_sync(&permit, fixture_collection()));
        let request = service.begin_title_search(&permit).unwrap();

        assert!(service.complete_sync(
            &permit,
            BrowseCollection::try_new(vec![note("replacement", "Replacement", "")]).unwrap()
        ));
        assert_eq!(
            service.publish_title_search(&request, "shared", 0, |_| panic!(
                "superseded search published"
            )),
            Err(TitleSearchError::StaleCollection)
        );

        let request = service.begin_title_search(&permit).unwrap();
        transition(&mut service, &mut Clipboard);
        assert_eq!(
            service.publish_title_search(&request, "replacement", 0, |_| panic!(
                "revoked search published"
            )),
            Err(TitleSearchError::StaleSession)
        );

        let current = unlock(&mut service);
        assert!(matches!(
            service.begin_title_search(&current),
            Err(TitleSearchError::CollectionUnavailable)
        ));
        assert!(!service.complete_sync(&permit, fixture_collection()));
        assert!(service.complete_sync(&current, fixture_collection()));
        assert_eq!(
            service.publish_title_search(&request, "replacement", 0, |_| panic!(
                "stale search published"
            )),
            Err(TitleSearchError::StaleSession)
        );
    }
}
