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
        let creatable = matches!(label, "Secure Note" | "Credit Card" | "Identity" | "Login");
        assert_eq!(row.category.sample_creatable(), creatable);
        assert_eq!(row.creation == "Session only", creatable);
    }
    assert_eq!(ids.len(), 21);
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
