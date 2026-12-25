use deephatch_import_preview::sample::{
    Kind, Mapping, Omission, SessionItem, Source, preview, session_item, session_note,
};

#[test]
fn sample_preview_has_one_value_free_row_per_item_and_exact_loss_reasons() {
    use Omission::*;
    for (source, expected) in [
        (
            Source::OnePassword,
            [
                (Kind::SecureNote, Mapping::SecureNote, vec![]),
                (
                    Kind::Login,
                    Mapping::Review,
                    vec![Credentials, History, Hotp, Passkey],
                ),
                (
                    Kind::Card,
                    Mapping::Unsupported,
                    vec![Inactive, UnsupportedType],
                ),
                (Kind::SecureNote, Mapping::Review, vec![Files]),
                (Kind::Card, Mapping::Card, vec![]),
                (Kind::Identity, Mapping::Identity, vec![]),
                (Kind::Login, Mapping::Login, vec![]),
            ],
        ),
        (
            Source::Bitwarden,
            [
                (
                    Kind::Login,
                    Mapping::Review,
                    vec![Credentials, Totp, Passkey],
                ),
                (Kind::SecureNote, Mapping::SecureNote, vec![]),
                (Kind::SecureNote, Mapping::Review, vec![CustomFields]),
                (Kind::Identity, Mapping::Unsupported, vec![UnsupportedType]),
                (Kind::Card, Mapping::Card, vec![]),
                (Kind::Identity, Mapping::Identity, vec![]),
                (Kind::Login, Mapping::Login, vec![]),
            ],
        ),
    ] {
        let rows = preview(source).unwrap();
        assert_eq!(rows.len(), expected.len());
        assert_eq!(rows, preview(source).unwrap());
        let text = format!("{rows:?}");
        for marker in [
            "omitted-",
            "otpauth://",
            "credentialId",
            "sample ",
            "Synthetic",
            "Example",
            "000000000000",
            "example.invalid",
            "gallery",
            "garden",
            ".sample",
            "-demo-only",
        ] {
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

#[test]
fn only_eligible_ordinals_round_trip_the_exact_synthetic_fields() {
    for (source, name, note, person, number, expiry, email) in [
        (
            Source::OnePassword,
            "1Password",
            1,
            "Ada",
            "0000000000001405",
            "203105",
            "ada-sample@example.invalid",
        ),
        (
            Source::Bitwarden,
            "Bitwarden",
            2,
            "Robin",
            "0000000000002607",
            "203207",
            "robin-sample@example.invalid",
        ),
    ] {
        for index in [0, 1, 2, 3, 4, 8, usize::MAX] {
            if index != note {
                assert!(session_item(source, index).is_err());
            }
        }
        let SessionItem::SecureNote(item) = session_item(source, note).unwrap() else {
            panic!("expected note")
        };
        assert_eq!(item.title, format!("{name} sample note"));
        let SessionItem::Card {
            title,
            holder,
            digits,
            month,
            year,
        } = session_item(source, 5).unwrap()
        else {
            panic!("expected card")
        };
        assert_eq!(title, format!("{name} sample card"));
        assert_eq!(holder, format!("{person} Example"));
        assert_eq!(format!("000000000000{digits}"), number);
        assert_eq!(format!("{year}{month}"), expiry);
        let SessionItem::Identity {
            title,
            first,
            last,
            alias,
        } = session_item(source, 6).unwrap()
        else {
            panic!("expected identity")
        };
        assert_eq!(title, format!("{name} sample identity"));
        assert_eq!(first, person);
        assert_eq!(last, "Example");
        assert_eq!(format!("{alias}@example.invalid"), email);
    }
}

#[test]
fn only_the_new_login_reconstructs_all_four_fields() {
    for (source, site, name) in [
        (Source::OnePassword, "gallery", "ada.sample"),
        (Source::Bitwarden, "garden", "robin.sample"),
    ] {
        let SessionItem::Login {
            title,
            website,
            username,
            password,
        } = session_item(source, 7).unwrap()
        else {
            panic!("expected Login")
        };
        assert!(title == format!("Sample {site} login"));
        assert!(website == site);
        assert!(username == name);
        assert!(password == format!("{site}-demo-only"));
    }
}

#[test]
fn title_check_only_sees_eligible_titles_and_returns_flags_without_values() {
    use deephatch_import_preview::sample::preview_with_matches;
    for (source, prefix, site) in [
        (Source::OnePassword, "1Password", "gallery"),
        (Source::Bitwarden, "Bitwarden", "garden"),
    ] {
        let rows = preview_with_matches(source, |title| {
            assert!(
                [
                    format!("{prefix} sample card"),
                    format!("{prefix} sample identity"),
                    format!("{prefix} sample note"),
                    format!("Sample {site} login")
                ]
                .iter()
                .any(|expected| expected == title)
            );
            title.ends_with("card") || title.ends_with("login")
        })
        .unwrap();
        assert_eq!(
            rows.iter()
                .filter_map(|(row, flag)| flag.then_some(row.ordinal))
                .collect::<Vec<_>>(),
            [5, 7]
        );
        assert!(!format!("{rows:?}").contains(site));
        assert_eq!(
            rows.into_iter().map(|(row, _)| row).collect::<Vec<_>>(),
            preview(source).unwrap()
        );
    }
}
