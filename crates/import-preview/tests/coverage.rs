use deephatch_import_preview::coverage::{CATEGORIES, Category, PASSKEY_ACTION, REVIEW_GUIDES};
use std::collections::BTreeSet;

#[test]
fn published_categories_and_review_only_rows_have_distinct_verified_identifiers() {
    // Independent fixture pinned to the evidence in the OpenSpec design.
    let expected = [
        ("Login", "001"),
        ("Secure Note", "003"),
        ("Credit Card", "002"),
        ("Identity", "004"),
        ("Password", "005"),
        ("Document", "006"),
        ("API Credential", "112"),
        ("Bank Account", "101"),
        ("Crypto Wallet", ""),
        ("Database", "102"),
        ("Driver License", "103"),
        ("Email Account", "111"),
        ("Medical Record", "113"),
        ("Membership", "105"),
        ("Outdoor License", "104"),
        ("Passport", "106"),
        ("Reward Program", "107"),
        ("SSH Key", "114"),
        ("Server", "110"),
        ("Social Security Number", "108"),
        ("Software License", "100"),
        ("Wireless Router", "109"),
        ("Custom category", ""),
        ("Unknown category", ""),
    ];
    assert_eq!(CATEGORIES.len(), expected.len());
    let mut ids = BTreeSet::new();
    for (row, (label, code)) in CATEGORIES.iter().zip(expected) {
        assert_eq!(row.category.coverage(), row);
        assert_eq!(row.label, label);
        assert_eq!(row.source_id, (!code.is_empty()).then_some(code));
        if let Some(id) = row.source_id {
            assert!(ids.insert(id));
            assert_eq!(Category::from_source_id(id), row.category);
        }
        for text in [
            row.display,
            row.creation,
            row.preservation,
            row.backend,
            row.action,
        ] {
            assert!(!text.trim().is_empty());
        }
        let creatable = !matches!(label, "Custom category" | "Unknown category");
        assert_eq!(row.category.sample_creatable(), creatable);
        let creation = match label {
            "Custom category" | "Unknown category" => "Unavailable",
            "Document" | "Crypto Wallet" | "Medical Record" | "SSH Key" => {
                "Session only · metadata only"
            }
            _ => "Session only",
        };
        assert_eq!(row.creation, creation, "{label}");
        if !matches!(label, "Secure Note" | "Credit Card" | "Identity" | "Login") {
            assert_eq!(row.preservation, "Keep the source · no transfer", "{label}");
        }
        if creatable {
            assert!(row.display.contains("explicit reveal"), "{label}");
        }
    }
    assert_eq!(ids.len(), 21);
    assert_eq!(
        CATEGORIES
            .iter()
            .filter(|row| row.category.sample_creatable())
            .count(),
        22
    );
    assert!(
        Category::CryptoWallet
            .coverage()
            .display
            .contains("unverified category ID")
    );
    assert_eq!(Category::from_source_id("crypto_wallet"), Category::Unknown);
}

#[test]
fn standalone_password_is_a_masked_session_editor_only() {
    let row = Category::Password.coverage();
    assert_eq!(row.display, "Masked offline sample with explicit reveal");
    assert_eq!(row.creation, "Session only");
    assert_eq!(row.preservation, "Keep the source · no transfer");
    assert_ne!(row.category, Category::Login);
}

#[test]
fn manual_review_guides_include_passkey_limits_even_without_markers() {
    for label in [
        "Passkeys",
        "One-time passwords",
        "Recovery codes",
        "SSH keys",
        "Attachments",
        "Password history",
    ] {
        assert!(
            REVIEW_GUIDES
                .iter()
                .any(|guide| guide.label == label && !guide.action.is_empty())
        );
    }
    for phrase in [
        "Desktop 1PUX",
        "Credential Exchange",
        "iOS",
        "Android",
        "register",
        "Test sign-in",
        "DeepHatch cannot",
    ] {
        assert!(PASSKEY_ACTION.contains(phrase));
    }
}

#[test]
fn examples_are_bounded_static_text_and_grant_no_new_capabilities() {
    let mut illustrated = 0;
    for row in CATEGORIES {
        if row.category == Category::Unknown {
            assert!(row.examples.is_empty());
            assert_eq!(row.display, "Unclassified count only");
            continue;
        }
        illustrated += 1;
        assert!((3..=4).contains(&row.examples.len()));
        if !row.category.sample_creatable() {
            assert!(row.display.contains("example only"));
            assert_eq!(row.creation, "Unavailable");
            assert_eq!(row.preservation, "Keep the source · no transfer");
        }
        let mut labels = BTreeSet::new();
        for field in row.examples {
            assert!(labels.insert(field.label));
            for (text, limit) in [(field.label, 24), (field.value, 40)] {
                assert!((1..=limit).contains(&text.len()));
                assert_eq!(text.trim(), text);
                assert!(
                    text.bytes()
                        .all(|b| b.is_ascii_alphabetic() || b" .-@".contains(&b))
                );
                if text.contains(['.', '@']) {
                    assert!(
                        text.ends_with(".example.invalid") || text.ends_with("@example.invalid")
                    );
                }
            }
        }
    }
    assert_eq!(illustrated, 23);
}

#[test]
fn sensitive_examples_have_no_material_to_reveal() {
    for (category, label) in [
        (Category::Login, "Password"),
        (Category::CreditCard, "Card number"),
        (Category::Password, "Password"),
        (Category::Document, "File"),
        (Category::ApiCredential, "Token"),
        (Category::BankAccount, "Account number"),
        (Category::CryptoWallet, "Recovery phrase"),
        (Category::Database, "Password"),
        (Category::DriverLicense, "License number"),
        (Category::MedicalRecord, "Clinical details"),
        (Category::Membership, "Member ID"),
        (Category::OutdoorLicense, "Permit number"),
        (Category::Passport, "Passport number"),
        (Category::RewardProgram, "Member ID"),
        (Category::SshKey, "Private key"),
        (Category::SocialSecurityNumber, "Identifier"),
        (Category::SoftwareLicense, "License key"),
        (Category::WirelessRouter, "Network password"),
        (Category::WirelessRouter, "Admin password"),
    ] {
        assert!(
            category
                .coverage()
                .examples
                .iter()
                .any(|field| field.label == label && field.value == "Not included")
        );
    }
}
