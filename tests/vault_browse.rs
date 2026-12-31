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

const SCALE_ITEMS: usize = 10_000;
const SCALE_BROAD_QUERY: &str = "CAFÉ";
const SCALE_NARROW_QUERY: &str = "final marker";
const SCALE_MISSING_QUERY: &str = "absent title";

fn scale_collection() -> BrowseCollection {
    let items = (1..=SCALE_ITEMS)
        .rev()
        .map(|number| {
            let title = match number {
                100 | 101 => "Café 東京 shared title".to_owned(),
                SCALE_ITEMS => "Café 東京 final marker".to_owned(),
                _ => format!("Café 東京 synthetic section {} 🐣", number % 24),
            };
            note(
                &format!("synthetic-scale-{number:05}"),
                &title,
                &format!("Synthetic note contents for item {number}."),
            )
        })
        .collect();
    BrowseCollection::try_new(items).unwrap()
}

#[test]
fn title_search_at_scale_keeps_page_selections_stable_until_lock() {
    use deephatch_core::vault_browse::TITLE_SEARCH_PAGE_SIZE;

    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, scale_collection()));
    let request = service.begin_title_search(&permit).unwrap();

    let mut selections = Vec::new();
    for offset in (0..SCALE_ITEMS).step_by(TITLE_SEARCH_PAGE_SIZE) {
        service
            .publish_title_search(&request, SCALE_BROAD_QUERY, offset, |results| {
                let next_offset = (offset + TITLE_SEARCH_PAGE_SIZE).min(SCALE_ITEMS);
                assert_eq!(results.matches.len(), next_offset - offset);
                assert_eq!(results.has_more, next_offset < SCALE_ITEMS);
                for (index, row) in results.matches.iter().enumerate() {
                    let number = offset + index + 1;
                    assert_eq!(row.id, format!("synthetic-scale-{number:05}"));
                    if [100, 101, SCALE_ITEMS].contains(&number) {
                        selections.push((number, row.selection.clone()));
                    }
                }
            })
            .unwrap();
    }
    assert_eq!(selections.len(), 3);

    for (query, expected_id) in [
        (SCALE_NARROW_QUERY, Some("synthetic-scale-10000")),
        (SCALE_MISSING_QUERY, None),
    ] {
        service
            .publish_title_search(&request, query, 0, |results| {
                assert!(!results.has_more);
                assert_eq!(results.matches.len(), usize::from(expected_id.is_some()));
                assert_eq!(results.matches.first().map(|row| row.id), expected_id);
            })
            .unwrap();
    }

    for (number, selection) in &selections {
        service
            .publish_browse_detail(&permit, selection, |detail| {
                let BrowseDetail::SecureNote { id, title, notes } = detail else {
                    panic!("expected a Secure Note");
                };
                assert_eq!(id, format!("synthetic-scale-{number:05}"));
                assert_eq!(notes, format!("Synthetic note contents for item {number}."));
                if *number != SCALE_ITEMS {
                    assert_eq!(title, "Café 東京 shared title");
                }
            })
            .unwrap();
    }

    service.lock(&mut Clipboard);
    assert!(service.permit().is_none());
    assert!(permit.cancellation().is_cancelled());
    assert_eq!(
        service.publish_title_search(&request, SCALE_BROAD_QUERY, 0, |_| panic!(
            "locked search published"
        )),
        Err(TitleSearchError::StaleSession)
    );
    for (_, selection) in &selections {
        assert_eq!(
            service
                .publish_browse_detail(&permit, selection, |_| panic!("locked detail published")),
            Err(BrowseError::StaleSession)
        );
    }

    let new_permit = unlock(&mut service);
    assert!(matches!(
        service.begin_title_search(&new_permit),
        Err(TitleSearchError::CollectionUnavailable)
    ));
    assert!(service.complete_sync(&new_permit, scale_collection()));
    assert_eq!(
        service.publish_title_search(&request, SCALE_BROAD_QUERY, 0, |_| panic!(
            "old search published after re-unlock"
        )),
        Err(TitleSearchError::StaleSession)
    );
    for (_, selection) in &selections {
        assert_eq!(
            service.publish_browse_detail(&new_permit, selection, |_| panic!(
                "old selection published after re-unlock"
            )),
            Err(BrowseError::StaleSelection)
        );
    }
}

#[test]
#[ignore = "manual release-mode measurement"]
fn measure_title_search_10k() {
    use deephatch_core::vault_browse::TITLE_SEARCH_PAGE_SIZE;
    use std::{hint::black_box, time::Instant};

    const WARMUP: usize = 50;
    const SAMPLES: usize = 500;

    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, scale_collection()));
    println!("Native title search over {SCALE_ITEMS} synthetic items ({SAMPLES} samples per case)");

    for (label, query, offset) in [
        ("broad first page", SCALE_BROAD_QUERY, 0),
        ("narrow first page", SCALE_NARROW_QUERY, 0),
        ("no matches", SCALE_MISSING_QUERY, 0),
        (
            "broad last page",
            SCALE_BROAD_QUERY,
            SCALE_ITEMS - TITLE_SEARCH_PAGE_SIZE,
        ),
    ] {
        let search = || {
            let request = service.begin_title_search(&permit).unwrap();
            service
                .publish_title_search(&request, black_box(query), offset, |results| {
                    black_box(results);
                })
                .unwrap();
        };
        for _ in 0..WARMUP {
            search();
        }
        let mut elapsed: Vec<_> = (0..SAMPLES)
            .map(|_| {
                let start = Instant::now();
                search();
                start.elapsed()
            })
            .collect();
        elapsed.sort_unstable();
        let percentile_micros = |percentile: usize| {
            elapsed[(SAMPLES * percentile).div_ceil(100) - 1].as_secs_f64() * 1_000_000.0
        };
        println!(
            "{label:>18}  p50 {:>7.2} µs  p95 {:>7.2} µs",
            percentile_micros(50),
            percentile_micros(95)
        );
    }
}

#[test]
fn record_values_require_known_unique_fields_and_bounded_text() {
    use deephatch_core::vault_browse::RecordKind;
    let record = |fields| {
        BrowseCollection::try_new(vec![BrowseItem::Record {
            id: "sample".into(),
            title: "title".into(),
            kind: RecordKind::Card,
            fields,
        }])
    };
    assert!(record(vec![]).is_ok());
    assert!(record(vec![("number".into(), "é".repeat(256))]).is_ok());
    for fields in [
        vec![("email".into(), "wrong kind".into())],
        vec![("future".into(), "unknown".into())],
        vec![("number".into(), "1".into()), ("number".into(), "2".into())],
        vec![("number".into(), "é".repeat(257))],
        vec![("number".into(), "a\nb".into())],
        vec![("number".into(), " ".into())],
    ] {
        assert_eq!(record(fields).err(), Some(BrowseInputError::InvalidFields));
    }
}

#[test]
fn standalone_password_requires_exactly_one_bounded_password_field() {
    use deephatch_core::vault_browse::RecordKind;
    let record = |fields| {
        BrowseCollection::try_new(vec![BrowseItem::Record {
            id: "sample".into(),
            title: "title".into(),
            kind: RecordKind::SamplePassword,
            fields,
        }])
    };
    assert_eq!(
        RecordKind::SamplePassword.label("password"),
        Some("Password")
    );
    assert!(record(vec![("password".into(), "é".repeat(64))]).is_ok());
    for fields in [
        vec![],
        vec![("username".into(), "alias".into())],
        vec![("website".into(), "site".into())],
        vec![
            ("password".into(), "demo".into()),
            ("password".into(), "other".into()),
        ],
        vec![("password".into(), "é".repeat(65))],
        vec![("password".into(), " ".into())],
        vec![("password".into(), "a\nb".into())],
    ] {
        assert_eq!(record(fields).err(), Some(BrowseInputError::InvalidFields));
    }
}

#[test]
fn structured_sample_snapshot_validates_exact_order_and_preserves_distinct_kinds() {
    use deephatch_core::vault_browse::{RecordKind, SampleSchema};
    let database = SampleSchema::from_wire("sample_database").unwrap();
    let server = SampleSchema::from_wire("sample_server").unwrap();
    assert_eq!(database.labels(), server.labels());
    assert_ne!(database, server);
    assert!(SampleSchema::from_wire("sample_custom").is_none());
    let record = |fields| {
        BrowseCollection::try_new(vec![BrowseItem::Record {
            id: "demo".into(),
            title: "Practice".into(),
            kind: RecordKind::Structured(database),
            fields,
        }])
    };
    let valid: Vec<_> = database
        .labels()
        .iter()
        .map(|label| ((*label).to_owned(), "é".repeat(64)))
        .collect();
    assert!(record(valid.clone()).is_ok());
    let mut swapped = valid.clone();
    swapped.swap(0, 1);
    let mut too_long = valid.clone();
    too_long[1].1.push('a');
    let mut duplicated = valid.clone();
    duplicated.push(valid[0].clone());
    for fields in [vec![], valid[..2].to_vec(), swapped, too_long, duplicated] {
        assert_eq!(record(fields).err(), Some(BrowseInputError::InvalidFields));
    }
}

#[test]
fn selection_changes_require_the_exact_snapshot_id_and_kind() {
    let mut service = Service::new();
    let permit = unlock(&mut service);
    assert!(service.complete_sync(&permit, fixture_collection()));
    let id = "synthetic-note-north";
    let selection = choose(&service, &permit, id);
    let next = service
        .with_session(&permit, |_, snapshot| {
            let current = snapshot.unwrap();
            assert!(
                current
                    .with_selection_change(&selection, "synthetic-note-south", None)
                    .is_none()
            );
            assert!(
                current
                    .with_selection_change(&selection, id, Some(note("new-id", "Title", "Body")))
                    .is_none()
            );
            let card = BrowseItem::Record {
                id: id.into(),
                title: "Title".into(),
                kind: deephatch_core::vault_browse::RecordKind::Card,
                fields: vec![],
            };
            assert!(
                current
                    .with_selection_change(&selection, id, Some(card))
                    .is_none()
            );
            current
                .with_selection_change(&selection, id, Some(note(id, "New", "Body")))
                .unwrap()
        })
        .unwrap();
    assert!(next.with_selection_change(&selection, id, None).is_none());
    assert!(service.complete_sync(&permit, next));
    let fresh = choose(&service, &permit, id);
    service
        .publish_browse_detail(&permit, &fresh, |detail| {
            assert!(matches!(
                detail,
                BrowseDetail::SecureNote {
                    title: "New",
                    notes: "Body",
                    ..
                }
            ));
        })
        .unwrap();
}

#[test]
fn added_batch_rejects_empty_overflow_invalid_or_colliding_rows_as_a_unit() {
    let current = BrowseCollection::try_new(vec![note("old", "Original", "Body")]).unwrap();
    let first = note("first", "Added", "Body");
    let second = note("second", "Added", "Body");
    assert!(current.with_added_items(vec![], 3).is_none());
    assert!(
        current
            .with_added_items(vec![first.clone(), second.clone()], 2)
            .is_none()
    );
    for invalid in [
        note("old", "Duplicate", "Body"),
        first.clone(),
        note("", "Invalid", "Body"),
    ] {
        assert!(
            current
                .with_added_items(vec![first.clone(), invalid], 3)
                .is_none()
        );
    }
    assert!(current.with_added_items(vec![first, second], 3).is_some());
}

#[test]
fn matching_titles_are_whole_trimmed_and_ascii_case_only() {
    let vault = BrowseCollection::try_new(vec![
        note("a", "  Café  Garden  ", "Body"),
        BrowseItem::Unsupported {
            id: "b".into(),
            title: "Library".into(),
            kind: UnsupportedItemKind::Card,
        },
    ])
    .unwrap();
    assert!(vault.has_matching_title(" CAFé  garden "));
    assert!(vault.has_matching_title("library"));
    for different in ["CAFÉ  garden", "Café Garden", "Café", "Lib", "Body", "b"] {
        assert!(!vault.has_matching_title(different));
    }
}

#[test]
fn synced_login_is_exact_bounded_and_cannot_be_replaced_or_removed() {
    use deephatch_core::vault_browse::RecordKind;
    let login = |fields| BrowseItem::Record {
        id: "login".into(),
        title: "Title".into(),
        kind: RecordKind::SyncedLogin,
        fields,
    };
    let fields = vec![
        ("website".into(), "https://example.invalid".into()),
        ("username".into(), "alias".into()),
        ("password".into(), "é".repeat(256)),
    ];
    for value in [
        "",
        "  ",
        "tab\t",
        "a\u{2028}b",
        "a\u{2029}b",
        "x\u{85}",
        &"é".repeat(257),
    ] {
        let mut bad = fields.clone();
        bad[2].1 = value.into();
        assert!(BrowseCollection::try_new(vec![login(bad)]).is_err());
    }
    let mut swapped = fields.clone();
    swapped.swap(0, 1);
    for bad in [fields[..2].to_vec(), swapped, vec![]] {
        assert!(BrowseCollection::try_new(vec![login(bad)]).is_err());
    }
    let mut service = Service::new();
    let permit = unlock(&mut service);
    let collection = BrowseCollection::try_new(vec![login(fields.clone())]).unwrap();
    assert!(service.complete_sync(&permit, collection));
    let selection = choose(&service, &permit, "login");
    service
        .with_session(&permit, |_, index| {
            let items = index.unwrap();
            assert!(
                items
                    .with_selection_change(&selection, "login", None)
                    .is_none()
            );
            assert!(
                items
                    .with_selection_change(&selection, "login", Some(login(fields)))
                    .is_none()
            );
        })
        .unwrap();
}
