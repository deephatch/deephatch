use deephatch_import_preview::sample::{Kind, Mapping, Omission, Source, preview, session_note};

#[test]
fn sample_preview_has_one_value_free_row_per_item_and_exact_loss_reasons() {
    use Omission::*;
    for (source, expected) in [
        (
            Source::OnePassword,
            [
                (Kind::SecureNote, Mapping::SecureNote, vec![]),
                (Kind::Login, Mapping::Review, vec![Credentials, History]),
                (
                    Kind::Card,
                    Mapping::Unsupported,
                    vec![Inactive, UnsupportedType],
                ),
                (Kind::SecureNote, Mapping::Review, vec![Files]),
            ],
        ),
        (
            Source::Bitwarden,
            [
                (Kind::Login, Mapping::Review, vec![Credentials]),
                (Kind::SecureNote, Mapping::SecureNote, vec![]),
                (Kind::SecureNote, Mapping::Review, vec![CustomFields]),
                (Kind::Identity, Mapping::Unsupported, vec![UnsupportedType]),
            ],
        ),
    ] {
        let rows = preview(source).unwrap();
        assert_eq!(rows.len(), expected.len());
        assert_eq!(rows, preview(source).unwrap());
        let text = format!("{rows:?}");
        for marker in ["omitted-", "sample note", "Synthetic"] {
            assert!(!text.contains(marker));
        }
        for (index, (row, expected)) in rows.into_iter().zip(expected).enumerate() {
            assert_eq!(row.ordinal, index + 1);
            assert_eq!((row.kind, row.mapping, row.omissions), expected);
        }
    }
}

#[test]
fn explicit_action_returns_only_the_eligible_note_from_that_source() {
    for (source, name, ordinal) in [
        (Source::OnePassword, "1Password", 1),
        (Source::Bitwarden, "Bitwarden", 2),
    ] {
        let rows = preview(source).unwrap();
        let eligible: Vec<_> = rows
            .iter()
            .filter(|row| row.mapping == Mapping::SecureNote)
            .map(|row| row.ordinal)
            .collect();
        assert_eq!(eligible, [ordinal]);
        let note = session_note(source).unwrap();
        assert_eq!(note.title, format!("{name} sample note"));
        assert_eq!(
            note.notes,
            format!("Synthetic {name} note for this session only.")
        );
    }
}
