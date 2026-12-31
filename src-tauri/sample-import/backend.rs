use deephatch_desktop::{
    GuideCategory, GuideCheck, GuideExample, ImportBackend, ImportGuide, ImportItem, ImportRow,
    ImportSource,
};
use deephatch_import_preview::sample::{self, Kind, Mapping, Omission, SessionItem, Source};

fn guide() -> ImportGuide {
    use deephatch_import_preview::coverage::{CATEGORIES, REVIEW_GUIDES};
    ImportGuide {
        categories: CATEGORIES
            .iter()
            .map(|row| GuideCategory {
                examples: row
                    .examples
                    .iter()
                    .map(|field| GuideExample {
                        label: field.label,
                        value: field.value,
                    })
                    .collect(),
                label: row.label,
                display: row.display,
                creation: row.creation,
                preservation: row.preservation,
                backend: row.backend,
                action: row.action,
            })
            .collect(),
        checks: REVIEW_GUIDES
            .iter()
            .map(|row| GuideCheck {
                label: row.label,
                action: row.action,
            })
            .collect(),
    }
}

fn fixture(source: ImportSource) -> Option<Source> {
    match source {
        ImportSource::OnePassword => Some(Source::OnePassword),
        ImportSource::Bitwarden => Some(Source::Bitwarden),
        ImportSource::Archive => None,
    }
}

fn preview(source: ImportSource, matches: &dyn Fn(&str) -> bool) -> Option<Vec<ImportRow>> {
    let rows = sample::preview_with_matches(fixture(source)?, matches).ok()?;
    Some(
        rows.into_iter()
            .map(|(row, collision)| ImportRow {
                collision,
                ordinal: row.ordinal,
                kind: match row.kind {
                    Kind::SecureNote => "secure_note",
                    Kind::Login => "login",
                    Kind::Card => "card",
                    Kind::Identity => "identity",
                    Kind::Other => "other",
                },
                mapping: match row.mapping {
                    Mapping::SecureNote => "secure_note",
                    Mapping::Login => "login",
                    Mapping::Card => "card",
                    Mapping::Identity => "identity",
                    Mapping::Review => "review",
                    Mapping::Unsupported => "unsupported",
                },
                omissions: row
                    .omissions
                    .into_iter()
                    .map(|code| match code {
                        Omission::Credentials => "credentials",
                        Omission::History => "history",
                        Omission::Passkey => "passkey",
                        Omission::Hotp => "hotp",
                        Omission::Totp => "totp",
                        Omission::CustomFields => "custom_fields",
                        Omission::Files => "files",
                        Omission::Inactive => "inactive",
                        Omission::UnsupportedType => "unsupported_type",
                    })
                    .collect(),
            })
            .collect(),
    )
}

fn item(source: ImportSource, ordinal: usize) -> Option<ImportItem> {
    let source = fixture(source)?;
    Some(convert(sample::session_item(source, ordinal).ok()?))
}

fn convert(item: SessionItem) -> ImportItem {
    match item {
        SessionItem::SecureNote(note) => ImportItem::SecureNote {
            title: note.title,
            notes: note.notes,
        },
        SessionItem::Login {
            title,
            website,
            username,
            password,
        } => ImportItem::Login {
            title,
            website,
            username,
            password,
        },
        SessionItem::Card {
            title,
            holder,
            digits,
            month,
            year,
        } => ImportItem::Card {
            title,
            holder,
            digits,
            month,
            year,
        },
        SessionItem::Identity {
            title,
            first,
            last,
            alias,
        } => ImportItem::Identity {
            title,
            first,
            last,
            alias,
        },
    }
}

pub(super) fn adapter() -> ImportBackend {
    ImportBackend {
        archive: |matches| {
            let archive = deephatch_import_preview::stage::FictionalArchive::preview(matches)?;
            Some((
                archive.note_collision,
                archive.login_collision,
                Box::new(move |ordinal| archive.approve(ordinal).map(convert)),
            ))
        },
        preview,
        item,
        guide,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_zip_decisions_are_distinct_and_have_no_stateless_fallback() {
        for (ordinal, expected) in [
            (1, "North route via the lighthouse."),
            (2, "South route via the gardens."),
        ] {
            let (collision, login_match, approval) =
                (adapter().archive)(&|title| title == "Fictional travel plan").unwrap();
            assert!(collision && !login_match);
            let Some(ImportItem::SecureNote { title, notes }) = approval(ordinal) else {
                panic!("expected a note")
            };
            assert!(title == "Fictional travel plan" && notes == expected);
            assert!(item(ImportSource::Archive, ordinal).is_none());
        }
        for blocked in [3, 5] {
            assert!((adapter().archive)(&|_| false).unwrap().2(blocked).is_none());
        }
        let (note_match, login_match, approval) =
            (adapter().archive)(&|title| title == "Fictional lodge Login").unwrap();
        assert!(!note_match && login_match);
        let Some(ImportItem::Login {
            title,
            website,
            username,
            password,
        }) = approval(4)
        else {
            panic!("expected a Login")
        };
        assert!(
            title == "Fictional lodge Login"
                && website == "lodge"
                && username == "guest.sample"
                && password == "lodge-demo-only"
        );
        assert!(item(ImportSource::Archive, 4).is_none());
    }

    #[test]
    fn guide_keeps_every_category_and_review_action() {
        use deephatch_import_preview::coverage::{CATEGORIES, REVIEW_GUIDES};
        let result = guide();
        assert_eq!(result.categories.len(), 24);
        assert_eq!(result.checks.len(), 6);
        for (row, expected) in result.categories.iter().zip(CATEGORIES) {
            assert_eq!((row.label, row.action), (expected.label, expected.action));
            if expected.category == deephatch_import_preview::coverage::Category::Unknown {
                assert!(row.examples.is_empty());
            } else {
                assert!((3..=4).contains(&row.examples.len()));
            }
            assert_eq!(row.examples.len(), expected.examples.len());
            for (field, original) in row.examples.iter().zip(expected.examples) {
                assert_eq!((field.label, field.value), (original.label, original.value));
            }
        }
        for (check, expected) in result.checks.iter().zip(REVIEW_GUIDES) {
            assert_eq!(
                (check.label, check.action),
                (expected.label, expected.action)
            );
        }
    }

    #[test]
    fn wrapper_maps_both_sources_to_the_expected_renderer_codes() {
        for (source, expected) in [
            (
                ImportSource::OnePassword,
                [
                    ("secure_note", "secure_note", vec![]),
                    (
                        "login",
                        "review",
                        vec!["credentials", "history", "hotp", "passkey"],
                    ),
                    ("card", "unsupported", vec!["inactive", "unsupported_type"]),
                    ("secure_note", "review", vec!["files"]),
                    ("card", "card", vec![]),
                    ("identity", "identity", vec![]),
                    ("login", "login", vec![]),
                ],
            ),
            (
                ImportSource::Bitwarden,
                [
                    ("login", "review", vec!["credentials", "totp", "passkey"]),
                    ("secure_note", "secure_note", vec![]),
                    ("secure_note", "review", vec!["custom_fields"]),
                    ("identity", "unsupported", vec!["unsupported_type"]),
                    ("card", "card", vec![]),
                    ("identity", "identity", vec![]),
                    ("login", "login", vec![]),
                ],
            ),
        ] {
            let rows = preview(source, &|s| s.ends_with("card")).unwrap();
            assert_eq!(rows.len(), expected.len());
            for (index, (row, codes)) in rows.into_iter().zip(expected).enumerate() {
                assert_eq!(row.ordinal, index + 1);
                assert_eq!(row.collision, row.ordinal == 5);
                assert_eq!((row.kind, row.mapping, row.omissions), codes);
            }
        }
    }

    #[test]
    fn login_handoff_uses_only_the_selected_synthetic_source() {
        for (source, site, user) in [
            (ImportSource::OnePassword, "gallery", "ada.sample"),
            (ImportSource::Bitwarden, "garden", "robin.sample"),
        ] {
            let Some(ImportItem::Login {
                title,
                website,
                username,
                password,
            }) = item(source, 7)
            else {
                panic!("expected eligible login")
            };
            assert_eq!(title, format!("Sample {site} login"));
            assert_eq!(website, site);
            assert_eq!(username, user);
            assert!(password == format!("{site}-demo-only"));
        }
    }

    #[test]
    fn wrapper_hands_off_only_eligible_ordinals() {
        for (source, name) in [
            (ImportSource::OnePassword, "1Password"),
            (ImportSource::Bitwarden, "Bitwarden"),
        ] {
            let eligible = match source {
                ImportSource::OnePassword => 1,
                ImportSource::Bitwarden => 2,
                ImportSource::Archive => unreachable!(),
            };
            for blocked in [0, 3 - eligible, 3, 4, 8, usize::MAX] {
                assert!(item(source, blocked).is_none());
            }
            assert!(matches!(item(source, 5), Some(ImportItem::Card { .. })));
            assert!(matches!(item(source, 6), Some(ImportItem::Identity { .. })));
            let Some(ImportItem::SecureNote { title, notes: body }) = item(source, eligible) else {
                panic!("expected eligible note");
            };
            assert_eq!(title, format!("{name} sample note"));
            assert_eq!(
                body,
                format!("Synthetic {name} note for this session only.")
            );
        }
    }
}
