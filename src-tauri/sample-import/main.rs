//! Private developer demo with two embedded synthetic sources.
#[cfg(not(debug_assertions))]
compile_error!("The sample import host is for private debug builds only.");

use deephatch_desktop::{
    GuideCategory, GuideCheck, ImportBackend, ImportGuide, ImportRow, ImportSource,
    run_sample_import,
};
use deephatch_import_preview::sample::{self, Kind, Mapping, Omission, Source};

fn guide() -> ImportGuide {
    use deephatch_import_preview::coverage::{CATEGORIES, REVIEW_GUIDES};
    ImportGuide {
        categories: CATEGORIES
            .iter()
            .map(|row| GuideCategory {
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

fn fixture(source: ImportSource) -> Source {
    match source {
        ImportSource::OnePassword => Source::OnePassword,
        ImportSource::Bitwarden => Source::Bitwarden,
    }
}

fn preview(source: ImportSource) -> Option<Vec<ImportRow>> {
    let rows = sample::preview(fixture(source)).ok()?;
    Some(
        rows.into_iter()
            .map(|row| ImportRow {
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
                    Mapping::Review => "review",
                    Mapping::Unsupported => "unsupported",
                },
                omissions: row
                    .omissions
                    .into_iter()
                    .map(|code| match code {
                        Omission::Credentials => "credentials",
                        Omission::History => "history",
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

fn note(source: ImportSource) -> Option<(String, String)> {
    let note = sample::session_note(fixture(source)).ok()?;
    Some((note.title, note.notes))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_sample_import(ImportBackend {
        preview,
        note,
        guide,
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_keeps_every_category_and_review_action() {
        use deephatch_import_preview::coverage::{CATEGORIES, REVIEW_GUIDES};
        let result = guide();
        assert_eq!(result.categories.len(), 24);
        assert_eq!(result.checks.len(), 6);
        for (row, expected) in result.categories.iter().zip(CATEGORIES) {
            assert_eq!((row.label, row.action), (expected.label, expected.action));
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
                    ("login", "review", vec!["credentials", "history"]),
                    ("card", "unsupported", vec!["inactive", "unsupported_type"]),
                    ("secure_note", "review", vec!["files"]),
                ],
            ),
            (
                ImportSource::Bitwarden,
                [
                    ("login", "review", vec!["credentials"]),
                    ("secure_note", "secure_note", vec![]),
                    ("secure_note", "review", vec!["custom_fields"]),
                    ("identity", "unsupported", vec!["unsupported_type"]),
                ],
            ),
        ] {
            let rows = preview(source).unwrap();
            assert_eq!(rows.len(), expected.len());
            for (index, (row, codes)) in rows.into_iter().zip(expected).enumerate() {
                assert_eq!(row.ordinal, index + 1);
                assert_eq!((row.kind, row.mapping, row.omissions), codes);
            }
        }
    }

    #[test]
    fn wrapper_hands_off_only_the_selected_synthetic_note() {
        for (source, name) in [
            (ImportSource::OnePassword, "1Password"),
            (ImportSource::Bitwarden, "Bitwarden"),
        ] {
            let (title, body) = note(source).unwrap();
            assert_eq!(title, format!("{name} sample note"));
            assert_eq!(
                body,
                format!("Synthetic {name} note for this session only.")
            );
        }
    }
}
