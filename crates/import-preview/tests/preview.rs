//! Test-first behavior suite for the bounded read-only `.1pux` inventory
//! preview. Every fixture is synthetic and benign; no real exports.

mod fixtures;

use fixtures::*;
use zip::CompressionMethod;

use deephatch_import_preview::{Preview, PreviewError, preview_1pux};

fn preview(bytes: &[u8]) -> Preview {
    preview_1pux(bytes).expect("synthetic preview should succeed")
}

fn with_data(data: &[u8]) -> Vec<u8> {
    build_1pux(
        &[("export.attributes", ATTRIBUTES_V3), ("export.data", data)],
        CompressionMethod::Deflated,
    )
}

const ALL_SENTINELS: [&str; 11] = [
    SENTINEL_ACCOUNT_NAME,
    SENTINEL_ACCOUNT_EMAIL,
    SENTINEL_VAULT_NAME,
    SENTINEL_TITLE,
    SENTINEL_PASSWORD,
    SENTINEL_NOTES,
    SENTINEL_PWH,
    SENTINEL_SECTION,
    SENTINEL_FIELD,
    SENTINEL_DOC_NAME,
    SENTINEL_FILE_CHILD,
];

fn assert_no_sentinels(text: &str) {
    for sentinel in ALL_SENTINELS {
        assert!(!text.contains(sentinel), "sentinel leaked: {sentinel}");
    }
}

fn err(bytes: &[u8]) -> PreviewError {
    preview_1pux(bytes).expect_err("preview should reject")
}

fn with_attrs(attrs: &[u8]) -> Vec<u8> {
    build_1pux(
        &[("export.attributes", attrs), ("export.data", DATA_FULL)],
        CompressionMethod::Deflated,
    )
}

#[test]
fn accepted_archive_aggregates_counts() {
    let preview = preview(&good_1pux());
    assert_eq!(preview.accounts, 1);
    assert_eq!(preview.vaults, 1);
    assert_eq!(preview.active_items, 5);
    assert_eq!(preview.archived_items, 1);
    assert_eq!(preview.items.login, 2);
    assert_eq!(preview.items.credit_card, 1);
    assert_eq!(preview.items.secure_note, 1);
    assert_eq!(preview.items.identity, 1);
    assert_eq!(preview.items.unclassified, 1);
    assert_eq!(preview.archive_files, 1);
    assert_eq!(preview.warnings.items_with_password_history, 1);
    // The same item exposes both a document and a file reference; it counts once.
    assert_eq!(preview.warnings.items_with_documents_or_attachments, 1);
    assert_eq!(preview.warnings.items_with_section_fields, 1);
    assert_eq!(preview.warnings.items_unknown_category, 1);
}

#[test]
fn review_identifies_flagged_source_items_without_values() {
    let archive = good_1pux();
    let report = deephatch_import_preview::review_1pux(&archive).unwrap();
    assert_eq!(report.preview, preview(&archive));
    assert_eq!(report.omitted, 0);
    assert_eq!(
        report
            .items
            .iter()
            .map(|item| item.ordinal)
            .collect::<Vec<_>>(),
        [2, 5, 6]
    );

    let [archived, unclassified, document] = report.items.as_slice() else {
        panic!("expected three review rows");
    };
    assert!(archived.reasons.not_active);
    assert!(unclassified.reasons.unclassified_category);
    assert!(unclassified.reasons.password_history);
    assert!(unclassified.reasons.section_fields);
    assert!(!unclassified.reasons.files_referenced);
    assert!(document.reasons.files_referenced);
    assert!(!document.reasons.not_active);
    assert_no_sentinels(&format!("{report:?}"));
}

#[test]
fn review_keeps_first_128_flagged_rows_without_truncating_counts() {
    // Start with an unflagged item in a separate account so the review-row
    // ordinal cannot accidentally double as its source position.
    let flagged = r#"{"categoryUuid":"unknown-local-category","state":"active"}"#;
    let many = vec![flagged; 130].join(",");
    // Stored fixture isolates row bounds from the deflate-ratio policy.
    let data = format!(
        r#"{{"accounts":[{{"vaults":[{{"items":[{{"categoryUuid":"001","state":"active"}}]}}]}},{{"vaults":[{{"items":[{many}]}}]}}]}}"#
    );
    let archive = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Stored,
    );
    let report = deephatch_import_preview::review_1pux(&archive).unwrap();
    assert_eq!(report.preview.active_items, 131);
    assert_eq!(report.preview.items.unclassified, 130);
    assert_eq!(report.preview, preview(&archive));
    assert_eq!(report.items.len(), 128);
    assert_eq!(report.omitted, 2);
    assert!(
        report
            .items
            .iter()
            .zip(2..=129)
            .all(|(row, ordinal)| row.ordinal == ordinal)
    );
    assert!(!format!("{report:?}").contains("unknown-local-category"));
}

#[test]
fn review_retains_no_partial_rows_for_a_rejected_archive() {
    let invalid = with_data(br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","state":"archived"},{"categoryUuid":"unknown-local-category","state":null}]}]}]}"#);
    assert_eq!(
        deephatch_import_preview::review_1pux(&invalid),
        Err(PreviewError::InvalidExportData)
    );
}

#[test]
fn loss_preview_classifies_fields_and_checks_attachment_references() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};

    let data = br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active",
         "overview":{"title":"sentinel-title-7c31","sentinel-overview-key":"sentinel-overview-value"},
         "details":{"loginFields":[{"designation":"username","value":"sentinel-username"},
                    {"designation":"password","value":"sentinel-password-4f8a2"},
                    {"designation":"sentinel-unknown-designation","value":"sentinel-unmapped-login"}],
                    "passwordHistory":[{"value":"sentinel-password-history-6a44"}],
                    "sections":[{"title":"sentinel-section-title-3d08","fields":[
                      {"value":{"concealed":"sentinel-section-field-c917"}},
                      {"value":{"sshKey":"sentinel-ssh-key"}},
                      {"value":{"sshKey":null}},
                      {"value":{"passkey":"sentinel-passkey"}}]}]},
         "file":{"path":"files/sentinel-archive-child-5b60"}},
        {"categoryUuid":"003","state":"active",
         "details":{"notesPlain":"sentinel-notes-1b9f",
                    "attachments":[{"path":"files/sentinel-missing"},
                                   {"path":"files/sentinel-Archive-child-5b60"},
                                   {"path":"files/../sentinel-traversal"},null],
                    "documentAttributes":{"fileName":"sentinel-doc-filename-9d2e"},
                    "sentinel-detail-key":"sentinel-detail-value"}},
        {"categoryUuid":"sentinel-unknown-category","state":"archived",
         "overview":{"title":"sentinel-unsupported-title"},
         "sentinel-item-key":"sentinel-item-value"},
        {"categoryUuid":"002","state":"active","overview":{"title":"sentinel-card-title"}},
        {"categoryUuid":"004","state":"active","overview":{"title":"sentinel-identity-title"}}
    ]}]}]}"#;
    let archive = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data),
            (
                "files/sentinel-archive-child-5b60",
                b"sentinel-attachment-bytes",
            ),
            ("files/sentinel-orphan", b"sentinel-unused-bytes"),
        ],
        CompressionMethod::Stored,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.preview, preview(&archive));
    assert_eq!(plan.unreferenced_file_entries, 1);
    assert_eq!(plan.omitted, 0);
    let [login, note, archived, card, identity] = plan.items.as_slice() else {
        panic!("expected five loss preview rows");
    };
    assert_eq!(
        [
            login.ordinal,
            note.ordinal,
            archived.ordinal,
            card.ordinal,
            identity.ordinal
        ],
        [1, 2, 3, 4, 5]
    );
    assert_eq!(login.candidates.count(Field::Title), 1);
    assert_eq!(login.candidates.count(Field::LoginUsername), 1);
    assert_eq!(login.candidates.count(Field::LoginPassword), 1);
    assert_eq!(login.losses.count(Loss::UnmappedOverviewField), 1);
    assert_eq!(login.losses.count(Loss::UnmappedLoginField), 1);
    assert_eq!(login.losses.count(Loss::PasswordHistoryDeferred), 1);
    assert_eq!(login.losses.count(Loss::UnmappedSectionField), 1);
    assert_eq!(login.losses.count(Loss::SshKeyDeferred), 1);
    assert_eq!(login.losses.count(Loss::SshKeyMaterialMissing), 1);
    assert_eq!(login.losses.count(Loss::PasskeyDeferred), 1);
    assert_eq!(login.losses.count(Loss::AttachmentTransferDeferred), 1);
    assert_eq!(note.candidates.count(Field::NoteText), 1);
    assert_eq!(note.losses.count(Loss::AttachmentEntryMissing), 2);
    assert_eq!(note.losses.count(Loss::AttachmentReferenceUnresolved), 2);
    assert_eq!(note.losses.count(Loss::DocumentMetadataDeferred), 1);
    assert_eq!(note.losses.count(Loss::UnmappedDetailField), 1);
    assert_eq!(archived.candidates.count(Field::Title), 0);
    assert_eq!(archived.losses.count(Loss::NonActiveItem), 1);
    assert_eq!(archived.losses.count(Loss::UnsupportedCategory), 1);
    assert_eq!(archived.losses.count(Loss::UnmappedItemField), 1);
    for unsupported in [card, identity] {
        assert_eq!(unsupported.candidates.count(Field::Title), 0);
        assert_eq!(unsupported.losses.count(Loss::UnsupportedCategory), 1);
    }
    assert_eq!(plan.losses.count(Loss::UnsupportedCategory), 3);
    assert!(
        plan.losses
            .iter()
            .any(|(code, count)| (code, count) == (Loss::UnsupportedCategory, 3))
    );
    assert_eq!(
        note.candidates.iter().collect::<Vec<_>>(),
        [(Field::NoteText, 1)]
    );
    for code in Loss::ALL {
        assert!(!code.action().is_empty());
        assert!(!code.action().contains("sentinel-"));
    }
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn loss_preview_withholds_ambiguous_or_malformed_field_candidates() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};

    let archive = with_data(
        br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","overview":{"title":"first","title":"second"},
         "details":{"notesPlain":null,"loginFields":[{"designation":"username","value":"first"},
          {"designation":"username","value":"second"}, {"designation":"password","value":{}},
          {"designation":"password","designation":"username","value":"third"},false]}},
        {"categoryUuid":"003","state":"active","details":{"loginFields":[8],"notesPlain":23}}
    ]}]}]}"#,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.preview, preview(&archive));
    let [login, note] = plan.items.as_slice() else {
        panic!("expected two loss preview rows");
    };
    assert_eq!(login.candidates.count(Field::Title), 0);
    assert_eq!(login.losses.count(Loss::UnmappedOverviewField), 2);
    assert_eq!(login.candidates.count(Field::LoginUsername), 0);
    assert_eq!(login.candidates.count(Field::LoginPassword), 0);
    assert_eq!(login.losses.count(Loss::UnmappedLoginField), 5);
    assert_eq!(note.candidates.count(Field::NoteText), 0);
    assert_eq!(note.losses.count(Loss::UnmappedDetailField), 1);
    assert_eq!(note.losses.count(Loss::UnmappedLoginField), 1);
}

#[test]
fn loss_preview_withholds_designations_repeated_within_a_login_field() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};

    let archive = with_data(
        br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
          {"designation":"username","value":"sentinel-valid-user"},
          {"designation":"password","value":"sentinel-valid-password"},
          {"designation":"username","designation":"username","value":"sentinel-repeat-user"}]}},
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
          {"designation":"username","value":"sentinel-valid-user"},
          {"designation":"password","value":"sentinel-valid-password"},
          {"designation":"password","designation":"password","value":"sentinel-repeat-password"}]}},
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
          {"designation":"username","value":"sentinel-valid-user"},
          {"designation":"password","value":"sentinel-valid-password"},
          {"designation":"password","designation":"userna\u006de","value":"sentinel-conflict"}]}}
    ]}]}]}"#,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.preview, preview(&archive));
    let [repeat_username, repeat_password, conflict] = plan.items.as_slice() else {
        panic!("expected three loss preview rows");
    };
    assert_eq!(repeat_username.candidates.count(Field::LoginUsername), 0);
    assert_eq!(repeat_username.candidates.count(Field::LoginPassword), 1);
    assert_eq!(repeat_username.losses.count(Loss::UnmappedLoginField), 2);
    assert_eq!(repeat_password.candidates.count(Field::LoginUsername), 1);
    assert_eq!(repeat_password.candidates.count(Field::LoginPassword), 0);
    assert_eq!(repeat_password.losses.count(Loss::UnmappedLoginField), 2);
    assert_eq!(conflict.candidates.count(Field::LoginUsername), 0);
    assert_eq!(conflict.candidates.count(Field::LoginPassword), 0);
    assert_eq!(conflict.losses.count(Loss::UnmappedLoginField), 3);
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn loss_preview_requires_valid_unicode_for_text_candidates() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};

    let archive = with_data(
        br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active",
         "overview":{"title":"sentinel-title-\uD800"},
         "details":{"notesPlain":"sentinel-note-\uDC00","loginFields":[
          {"designation":"username","value":"sentinel-user-\uD800"},
          {"designation":"password","value":"sentinel-password-\uDC00"}]}},
        {"categoryUuid":"001","state":"active",
         "overview":{"title":"sentinel-title-\uD83D\uDE00"},
         "details":{"notesPlain":"sentinel-note-\uD83D\uDE00","loginFields":[
          {"designation":"username","value":"sentinel-user-\uD83D\uDE00"},
          {"designation":"password","value":"sentinel-password-\uD83D\uDE00"}]}}
    ]}]}]}"#,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.preview, preview(&archive));
    let [invalid, valid] = plan.items.as_slice() else {
        panic!("expected two loss preview rows");
    };
    for field in Field::ALL {
        assert_eq!(invalid.candidates.count(field), 0);
        assert_eq!(valid.candidates.count(field), 1);
    }
    assert_eq!(invalid.losses.count(Loss::UnmappedOverviewField), 1);
    assert_eq!(invalid.losses.count(Loss::UnmappedDetailField), 1);
    assert_eq!(invalid.losses.count(Loss::UnmappedLoginField), 2);
    assert_eq!(valid.losses.iter().count(), 0);
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn loss_preview_limits_rows_and_keeps_full_issue_totals() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};

    let items =
        vec![r#"{"categoryUuid":"001","state":"active","overview":{"title":"synthetic"}}"#; 128]
            .join(",");
    let data = format!(
        r#"{{"accounts":[{{"vaults":[{{"items":[{items},{{"categoryUuid":"017","state":"active","details":{{"passwordHistory":[1]}}}}]}}]}}]}}"#
    );
    let archive = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Stored,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.items.len(), 128);
    assert_eq!(plan.omitted, 1);
    assert_eq!(plan.items_needing_review, 1);
    assert_eq!(plan.items[126].ordinal, 127);
    assert_eq!(plan.items[127].ordinal, 129);
    assert_eq!(plan.items[127].losses.count(Loss::UnsupportedCategory), 1);
    assert_eq!(plan.candidates.count(Field::Title), 128);
    assert_eq!(plan.losses.count(Loss::UnsupportedCategory), 1);
    assert_eq!(plan.losses.count(Loss::PasswordHistoryDeferred), 1);
}

#[test]
fn loss_preview_reuses_archive_gate_and_suppresses_parser_errors() {
    use deephatch_import_preview::plan_1pux;

    let invalid = with_data(br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","state":"active"},{"categoryUuid":"001","state":"sentinel-invalid-state"}]}]}]}"#);
    let error = plan_1pux(&invalid).unwrap_err();
    assert_eq!(error, PreviewError::InvalidExportData);
    assert!(!format!("{error:?} {error}").contains("sentinel-"));
    let traversal = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("files/../sentinel-invalid-entry", b"x"),
        ],
        CompressionMethod::Stored,
    );
    assert_eq!(plan_1pux(&traversal), Err(PreviewError::EntryNameInvalid));
}

#[test]
fn success_debug_suppresses_all_content_sentinels() {
    let text = format!("{:?}", preview(&good_1pux()));
    assert_no_sentinels(&text);
}

#[test]
fn failure_debug_suppresses_all_content_sentinels() {
    // Same content, unsupported version: the error path must also stay
    // aggregate-only in Debug output.
    let text = format!("{:?}", err(&with_attrs(br#"{"version":2}"#)));
    assert_no_sentinels(&text);
}

#[test]
fn rejects_unexpected_export_version() {
    assert_eq!(
        err(&with_attrs(br#"{"version":2}"#)),
        PreviewError::UnsupportedExportVersion
    );
    // A string version is not the declared integer shape.
    assert_eq!(
        err(&with_attrs(br#"{"version":"3"}"#)),
        PreviewError::InvalidExportAttributes
    );
    assert_eq!(
        err(&with_attrs(br#"{"description":"x"}"#)),
        PreviewError::InvalidExportAttributes
    );
}

#[test]
fn rejects_unexpected_entries() {
    let extra_root = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("extra.json", b"{}"),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&extra_root), PreviewError::UnexpectedArchiveEntry);

    // Only direct children of files/ count; deeper paths are rejected.
    let deep = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("files/a/b.png", b"x"),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&deep), PreviewError::UnexpectedArchiveEntry);
}

#[test]
fn rejects_traversal_and_invalid_names() {
    let traversal = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("files/../escape.bin", b"x"),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&traversal), PreviewError::EntryNameInvalid);

    // Raw non-UTF-8 entry name.
    let mut bad_name = b"files/".to_vec();
    bad_name.extend_from_slice(&[0xFF, 0xFE]);
    bad_name.extend_from_slice(b".bin");
    let crafted = craft_1pux(&[
        stored("export.attributes", ATTRIBUTES_V3),
        stored("export.data", DATA_FULL),
        CraftedEntry {
            name: &bad_name,
            flags: 0,
            method: 0,
            compressed: 1,
            declared_uncompressed: 1,
            body: b"x",
        },
    ]);
    assert_eq!(err(&crafted), PreviewError::EntryNameInvalid);
}

#[test]
fn rejects_duplicate_names() {
    let case_variant = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("EXPORT.DATA", DATA_FULL),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&case_variant), PreviewError::DuplicateEntryName);

    let exact = craft_1pux(&[
        stored("export.attributes", ATTRIBUTES_V3),
        stored("export.data", DATA_FULL),
        stored("export.data", DATA_FULL),
    ]);
    assert_eq!(err(&exact), PreviewError::DuplicateEntryName);
}

#[test]
fn rejects_encrypted_and_unsupported_compression() {
    let encrypted = craft_1pux(&[
        CraftedEntry {
            name: b"export.attributes",
            flags: 1, // bit 0: encrypted
            method: 0,
            compressed: ATTRIBUTES_V3.len() as u32,
            declared_uncompressed: ATTRIBUTES_V3.len() as u32,
            body: ATTRIBUTES_V3,
        },
        stored("export.data", DATA_FULL),
    ]);
    assert_eq!(err(&encrypted), PreviewError::EntryEncrypted);

    let bzip2 = craft_1pux(&[
        CraftedEntry {
            name: b"export.attributes",
            flags: 0,
            method: 12, // bzip2, not enabled
            compressed: ATTRIBUTES_V3.len() as u32,
            declared_uncompressed: ATTRIBUTES_V3.len() as u32,
            body: ATTRIBUTES_V3,
        },
        stored("export.data", DATA_FULL),
    ]);
    assert_eq!(err(&bzip2), PreviewError::UnsupportedEntryCompression);
}

#[test]
fn rejects_declared_oversize_entry() {
    // Declared 9 MiB uncompressed in both headers: rejected before any read.
    let big = craft_1pux(&[
        stored("export.attributes", ATTRIBUTES_V3),
        CraftedEntry {
            name: b"export.data",
            flags: 0,
            method: 0,
            compressed: 64,
            declared_uncompressed: 9 * 1024 * 1024,
            body: &[0u8; 64],
        },
    ]);
    assert_eq!(err(&big), PreviewError::DeclaredEntryTooLarge);
}

#[test]
fn rejects_excessive_compression_ratio() {
    // Declared 3000:10 exceeds the 200:1 cap.
    let bomb = craft_1pux(&[
        CraftedEntry {
            name: b"export.attributes",
            flags: 0,
            method: 8,
            compressed: 10,
            declared_uncompressed: 3000,
            body: &[0u8; 10],
        },
        stored("export.data", DATA_FULL),
    ]);
    assert_eq!(err(&bomb), PreviewError::CompressionRatioExcessive);
}

#[test]
fn rejects_oversize_input() {
    let over = vec![0u8; 8 * 1024 * 1024 + 1];
    assert_eq!(err(&over), PreviewError::InputTooLarge);
}

#[test]
fn rejects_too_many_entries() {
    let names: Vec<_> = (0..126).map(|i| format!("files/c{i:03}")).collect();
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("export.attributes", ATTRIBUTES_V3),
        ("export.data", DATA_FULL),
    ];
    entries.extend(names.iter().map(|name| (name.as_str(), b"x".as_slice())));
    assert_eq!(
        preview(&build_1pux(&entries, CompressionMethod::Stored)).archive_files,
        126
    );
    entries.push(("files/one-extra", b"x"));
    assert_eq!(
        err(&build_1pux(&entries, CompressionMethod::Stored)),
        PreviewError::TooManyEntries
    );
}

#[test]
fn rejects_oversize_json() {
    // Declared 100 KiB attributes exceeds the 64 KiB bound.
    let big_attrs = craft_1pux(&[
        CraftedEntry {
            name: b"export.attributes",
            flags: 0,
            method: 0,
            compressed: 64,
            declared_uncompressed: 100 * 1024,
            body: &[0u8; 64],
        },
        stored("export.data", DATA_FULL),
    ]);
    assert_eq!(err(&big_attrs), PreviewError::ExportAttributesTooLarge);

    // Declared 3 MiB data exceeds the 2 MiB bound.
    let big_data = craft_1pux(&[
        stored("export.attributes", ATTRIBUTES_V3),
        CraftedEntry {
            name: b"export.data",
            flags: 0,
            method: 0,
            compressed: 64,
            declared_uncompressed: 3 * 1024 * 1024,
            body: &[0u8; 64],
        },
    ]);
    assert_eq!(err(&big_data), PreviewError::ExportDataTooLarge);
}

#[test]
fn rejects_deep_json() {
    // 40 nested arrays exceeds the depth-32 bound, including ignored data.
    // Embed deep but otherwise uninspected data under a valid inventory root.
    let mut deep = String::from(r#"{"accounts":[],"ignored":"#);
    for _ in 0..40 {
        deep.push('[');
    }
    for _ in 0..40 {
        deep.push(']');
    }
    deep.push('}');
    let bytes = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", deep.as_bytes()),
        ],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&bytes), PreviewError::ExportDepthExceeded);
}

#[test]
fn rejects_missing_required_entries() {
    let no_data = build_1pux(
        &[("export.attributes", ATTRIBUTES_V3)],
        CompressionMethod::Deflated,
    );
    assert_eq!(err(&no_data), PreviewError::MissingExportEntry);

    let no_attrs = build_1pux(&[("export.data", DATA_FULL)], CompressionMethod::Deflated);
    assert_eq!(err(&no_attrs), PreviewError::MissingExportEntry);
}

#[test]
fn shape_and_duplicate_rules() {
    let missing_vaults = with_data(br#"{"accounts":[{"categoryUuid":"001","state":"active"}]}"#);
    assert_eq!(err(&missing_vaults), PreviewError::InvalidExportData);

    let truncated = with_data(br#"{"accounts":"#);
    assert_eq!(err(&truncated), PreviewError::InvalidExportData);

    let duplicate = with_data(br#"{"accounts":[],"accounts":[]}"#);
    assert_eq!(err(&duplicate), PreviewError::InvalidExportData);

    let dup_item = with_data(
        br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","categoryUuid":"001","state":"active"}]}]}]}"#,
    );
    assert_eq!(err(&dup_item), PreviewError::InvalidExportData);

    let bad_state = with_data(
        br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","state":"unrecognized"}]}]}]}"#,
    );
    assert_eq!(err(&bad_state), PreviewError::InvalidExportData);
}

#[test]
fn rejects_not_a_zip() {
    assert_eq!(
        err(b"not a zip archive at all, just text"),
        PreviewError::ArchiveUnreadable
    );
}

#[test]
fn accepts_empty_aggregates() {
    let empty = with_data(br#"{"accounts":[]}"#);
    let preview = preview(&empty);
    assert_eq!(preview.accounts, 0);
    assert_eq!(preview.vaults, 0);
    assert_eq!(preview.active_items, 0);
    assert_eq!(preview.archived_items, 0);
    assert_eq!(preview.archive_files, 0);
}

#[test]
fn blanks_and_nested_values_do_not_get_reported_as_imported() {
    let data = br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","trashed":true,"details":{"passwordHistory":[],"sections":[{"fields":[]}]}},
        {"categoryUuid":"003","state":"trashed"},
        {"categoryUuid":"004","state":"archived","details":{"passwordHistory":null}}
    ]}]}]}"#;
    let counts = preview(&with_data(data));
    assert_eq!(
        (
            counts.active_items,
            counts.archived_items,
            counts.trashed_items
        ),
        (0, 1, 2)
    );
    assert_eq!(counts.warnings.items_with_password_history, 0);
    assert_eq!(counts.warnings.items_with_section_fields, 0);
}

#[test]
fn rejects_non_utf8_in_uninspected_json_values() {
    assert_eq!(
        err(&with_data(b"{\"accounts\":[],\"ignored\":\"\xff\"}")),
        PreviewError::InvalidExportData
    );
}

#[test]
fn accepts_stored_archive() {
    let stored_archive = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
        ],
        CompressionMethod::Stored,
    );
    let preview = preview(&stored_archive);
    assert_eq!(preview.accounts, 1);
    assert_eq!(preview.items.login, 2);
}

#[test]
fn planning_rejects_bad_crc_for_linked_and_unreferenced_attachment_bodies() {
    use deephatch_import_preview::plan_1pux;
    let body = b"sentinel-attachment-contents";
    for name in ["files/sentinel-archive-child-5b60", "files/sentinel-unused"] {
        let mut archive = build_1pux(
            &[
                ("export.attributes", ATTRIBUTES_V3),
                ("export.data", DATA_FULL),
                (name, body),
            ],
            CompressionMethod::Stored,
        );
        let offset = archive
            .windows(body.len())
            .position(|part| part == body)
            .unwrap();
        archive[offset] ^= 1;
        assert_eq!(preview(&archive).archive_files, 1);
        let error = plan_1pux(&archive).expect_err("damaged ZIP body");
        assert_eq!(error, PreviewError::InvalidEntryBody);
        assert!(!format!("{error:?} {error}").contains("sentinel-"));
    }
}

#[test]
fn planning_accounts_for_every_source_item_even_without_candidates() {
    use deephatch_import_preview::plan_1pux;
    let items = vec![r#"{"categoryUuid":"003","state":"active","details":{}}"#; 132].join(",");
    let data = format!(r#"{{"accounts":[{{"vaults":[{{"items":[{items}]}}]}}]}}"#);
    let plan = plan_1pux(&build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Stored,
    ))
    .unwrap();
    assert_eq!(plan.items.len(), 128);
    assert_eq!(plan.omitted, 4);
    assert_eq!(plan.items_needing_review, 132);
    assert_eq!(
        plan.losses
            .count(deephatch_import_preview::LossCode::NoCandidateFields),
        132
    );
    assert!(
        plan.items
            .iter()
            .all(|item| item.losses.iter().count() == 1)
    );
}

#[test]
fn planning_checks_actual_deflate_length_even_for_an_unreferenced_entry() {
    use deephatch_import_preview::plan_1pux;
    let child = b"files/sentinel-compressed";
    let body = b"sentinel-attachment";
    let archive = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("files/sentinel-compressed", body),
        ],
        CompressionMethod::Deflated,
    );
    let plan = plan_1pux(&archive).unwrap();
    assert_eq!(plan.unreferenced_file_entries, 1);
    assert_no_sentinels(&format!("{plan:?}"));
    // Alter both declared sizes consistently, leaving stream and CRC intact.
    let positions: Vec<_> = archive
        .windows(child.len())
        .enumerate()
        .filter_map(|(i, b)| (b == child).then_some(i))
        .collect();
    let [local, central] = positions[..] else {
        panic!("missing fixture headers")
    };
    for declared in [0, body.len() as u32 - 1, body.len() as u32 + 1] {
        let mut changed = archive.clone();
        for offset in [local - 30 + 22, central - 46 + 24] {
            changed[offset..offset + 4].copy_from_slice(&declared.to_le_bytes());
        }
        assert_eq!(preview(&changed).archive_files, 1);
        assert_eq!(plan_1pux(&changed), Err(PreviewError::InvalidEntryBody));
    }
}

#[test]
fn mismatched_or_ambiguous_form_metadata_never_promotes_passwords_to_usernames() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};
    let data = br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
            {"designation":"username","type":"P","value":"sentinel-hidden"},
            {"designation":"password","fieldType":"P","id":"","name":"password","value":"sentinel-password"}
        ]}},
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
            {"designation":"username","type":"E","fieldType":"E","value":"sentinel-conflict"},
            {"designation":"password","type":"P","type":"P","value":"sentinel-double"}
        ]}},
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
            {"designation":"username","type":"E","id":{},"value":"sentinel-invalid"},
            {"designation":"password","name":"a","name":"b","value":"sentinel-repeat"}
        ]}},
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
            {"designation":"username","fieldType":"E","value":"sentinel-email"},
            {"designation":"password","type":"P","value":"sentinel-pass"}
        ]}}
    ]}]}]}"#;
    let plan = plan_1pux(&with_data(data)).unwrap();
    assert_eq!(plan.items[0].candidates.count(Field::LoginUsername), 0);
    assert_eq!(plan.items[0].candidates.count(Field::LoginPassword), 1);
    assert_eq!(plan.items[0].losses.count(Loss::UnmappedLoginField), 1);
    for item in &plan.items[1..3] {
        assert_eq!(item.candidates.iter().count(), 0);
        assert_eq!(item.losses.count(Loss::UnmappedLoginField), 2);
    }
    assert_eq!(plan.items[3].candidates.count(Field::LoginUsername), 1);
    assert_eq!(plan.items[3].candidates.count(Field::LoginPassword), 1);
    assert_eq!(plan.items_needing_review, 3);
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn title_only_section_needs_review_even_with_a_title_candidate() {
    let data = br#"{"accounts":[{"vaults":[{"items":[
      {"categoryUuid":"003","state":"active","overview":{"title":"sentinel-title"},
       "details":{"sections":[{"name":"sentinel-section","title":"sentinel-label","fields":[]}]}}
    ]}]}]}"#;
    let plan = deephatch_import_preview::plan_1pux(&with_data(data)).unwrap();
    assert_eq!(plan.items_needing_review, 1);
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn destinations_are_proposals_and_hidden_fields_stay_unmapped() {
    use deephatch_import_preview::{
        CandidateTarget, FieldCandidate as Field, LossCode as Loss, plan_1pux,
    };
    let data = br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"loginFields":[
            {"designation":"username","type":"T","value":"sentinel-user"},
            {"designation":"password","fieldType":"P","value":"sentinel-password"}
        ]}},
        {"categoryUuid":"003","state":"active","overview":{"title":"sentinel-note"},
         "details":{"notesPlain":"sentinel-body","sections":[{"title":"sentinel-label","fields":[
            {"value":{"concealed":"sentinel-concealed"}},
            {"value":{"concealed":"sentinel-mixed","other":"sentinel-unknown"}},
            {"value":{"concealed":"sentinel-repeated"},"value":{"text":"sentinel-repeated"}},
            {"value":{"sshKey":" "}},{"value":{"sshKey":{}}}
         ]}]}},
        {"categoryUuid":"003","state":"active","details":{"sections":[{"fields":[
            {"value":{"concealed":"sentinel-only"}}
        ]}]}},
        {"categoryUuid":"001","state":"archived","overview":{"title":"sentinel-archived"}},
        {"categoryUuid":"002","state":"active","overview":{"title":"sentinel-card"}}
    ]}]}]}"#;
    let plan = plan_1pux(&with_data(data)).unwrap();
    let [login, note, concealed, archived, card] = plan.items.as_slice() else {
        panic!("expected five preview rows");
    };
    assert_eq!(login.target, Some(CandidateTarget::Login));
    assert_eq!(note.target, Some(CandidateTarget::SecureNote));
    assert_eq!(Field::Title.destination_path(), "name");
    assert_eq!(Field::NoteText.destination_path(), "notes");
    assert_eq!(Field::LoginUsername.destination_path(), "login.username");
    assert_eq!(Field::LoginPassword.destination_path(), "login.password");
    assert_eq!(note.losses.count(Loss::SectionMetadataDeferred), 1);
    assert_eq!(note.losses.count(Loss::ConcealedFieldDeferred), 3);
    assert_eq!(note.losses.count(Loss::SshKeyMaterialMissing), 2);
    assert_eq!(plan.losses.count(Loss::ConcealedFieldDeferred), 4);
    assert_eq!(plan.items_needing_review, 4);
    for item in [concealed, archived, card] {
        assert_eq!(item.target, None);
        assert_eq!(item.candidates.iter().count(), 0);
    }
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn ambiguous_type_metadata_is_counted_beyond_the_review_window() {
    use deephatch_import_preview::{FieldCandidate as Field, LossCode as Loss, plan_1pux};
    let mut items = Vec::new();
    for field in [
        r#""type":"P","fieldType":"T""#,
        r#""fieldType":"T","field\u0054ype":"T""#,
        r#""type":null"#,
        r#""type":"unknown""#,
        r#""name":23"#,
        r#""id":"sentinel-\uD800""#,
    ] {
        for _ in 0..24 {
            items.push(format!(r#"{{"categoryUuid":"001","state":"active","details":{{"loginFields":[{{"designation":"username","value":"sentinel-hidden",{field}}}]}}}}"#));
        }
    }
    let data = format!(
        r#"{{"accounts":[{{"vaults":[{{"items":[{}]}}]}}]}}"#,
        items.join(",")
    );
    let plan = plan_1pux(&with_data(data.as_bytes())).unwrap();
    assert_eq!(plan.items.len(), 128);
    assert_eq!(plan.omitted, 16);
    assert_eq!(plan.items_needing_review, 144);
    assert_eq!(plan.losses.count(Loss::UnmappedLoginField), 144);
    assert_eq!(plan.candidates.count(Field::LoginUsername), 0);
    assert!(!format!("{plan:?}").contains("sentinel-"));
}

#[test]
fn category_inventory_keeps_known_unmapped_types_and_does_not_guess_ids() {
    use deephatch_import_preview::{
        LossCode,
        coverage::{CATEGORIES, Category},
        plan_1pux,
    };
    let mut inputs: Vec<_> = CATEGORIES.iter().filter_map(|row| row.source_id).collect();
    inputs.extend([
        "115",
        "Crypto Wallet",
        "custom",
        "sentinel-custom-identifier",
        "1",
        "001 ",
    ]);
    let items: Vec<_> = inputs
        .iter()
        .map(|id| {
            serde_json::json!({
                "categoryUuid": id, "state": "active", "overview": {"title":"sentinel-title"}
            })
        })
        .collect();
    let data = serde_json::json!({"accounts":[{"vaults":[{"items":items}]}]});
    let report = plan_1pux(&with_data(data.to_string().as_bytes())).unwrap();
    assert_eq!(report.preview.items.unclassified, 6);
    assert_eq!(report.preview.warnings.items_unknown_category, 6);
    assert_eq!(report.preview.items.count(Category::CryptoWallet), 0);
    assert_eq!(report.preview.items.count(Category::Custom), 0);
    assert_eq!(report.preview.items.count(Category::Unknown), 6);
    assert_eq!(report.items.len(), 27);
    for (row, id) in report.items.iter().zip(inputs) {
        assert_eq!(row.category, Category::from_source_id(id));
        if row.category != Category::Unknown {
            assert_eq!(report.preview.items.count(row.category), 1);
        }
        let mapped = matches!(id, "001" | "003");
        assert_eq!(row.target.is_some(), mapped);
        assert_eq!(
            row.losses.count(LossCode::UnsupportedCategory),
            usize::from(!mapped)
        );
    }
    assert!(!format!("{report:?}").contains("sentinel"));
}

#[test]
fn mixed_security_markers_raise_review_without_exposing_values_or_promising_passkeys() {
    use deephatch_import_preview::{LossCode as L, coverage::PasskeyEvidence, plan_1pux};
    let archive = with_data(br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"sections":[{"fields":[
            {"value":{"totp":"sentinel-otp"}},
            {"value":{"recoveryCodes":["sentinel-codes"],"passkey":{"privateKey":"sentinel-pk"}}},
            {"value":{"sshKey":"sentinel-private"},"value":{"passkey":null}},
            {"value":{"otp":"sentinel-otp","totp":"sentinel-otp"}}
        ]}],"passwordHistory":[{"value":"sentinel-old"}]}},
        {"categoryUuid":"114","state":"active","details":{"documentAttributes":{"name":"sentinel-doc"}}}
    ]}]}]}"#);
    let report = plan_1pux(&archive).unwrap();
    assert_eq!(report.passkey_evidence(), PasskeyEvidence::MarkerOnly);
    assert_eq!(report.losses.count(L::OtpDeferred), 2);
    assert_eq!(report.losses.count(L::RecoveryCodesDeferred), 1);
    assert_eq!(report.losses.count(L::PasskeyDeferred), 2);
    assert_eq!(report.losses.count(L::SshKeyDeferred), 1);
    assert_eq!(report.losses.count(L::SshKeyMaterialMissing), 1);
    assert_eq!(report.losses.count(L::DocumentMetadataDeferred), 1);
    assert_eq!(report.losses.count(L::PasswordHistoryDeferred), 1);
    assert!(report.losses.count(L::UnmappedSectionField) >= 3);
    assert!(report.items.iter().all(|row| row.target.is_none()));
    assert!(!format!("{report:?}").contains("sentinel"));
    assert_eq!(
        deephatch_import_preview::LossReport::default().passkey_evidence(),
        PasskeyEvidence::NotEstablished
    );
}

#[test]
fn hotp_is_an_additional_warning_per_field_even_for_repeated_or_mixed_values() {
    use deephatch_import_preview::{LossCode as L, plan_1pux};
    let archive = with_data(br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"sections":[{"fields":[
            {"value":{"totp":"otpauth://hotp/sentinel?secret=sentinel&counter=987654321"}},
            {"value":{"otp":" OTPAUTH:\/\/H\u004ftp/sentinel "}},
            {"value":{"otp":"otpauth://totp/sentinel","otp":"otpauth://hotp/sentinel","totp":"otpauth://hotp/sentinel"}},
            {"value":{"otp":"otpauth://hotp"},"value":{"passkey":null}},
            {"value":{"otp":"otpauth://hotp?counter=sentinel"}}
        ]}]}},
        {"categoryUuid":"003","state":"archived","details":{"sections":[{"fields":[
            {"value":{"totp":"otpauth://hotp/sentinel#fragment"}}
        ]}]}}
    ]}]}]}"#);
    let report = plan_1pux(&archive).unwrap();
    assert_eq!(report.losses.count(L::HotpDeferred), 6);
    assert_eq!(report.losses.count(L::OtpDeferred), 6);
    assert_eq!(report.items[0].losses.count(L::HotpDeferred), 5);
    assert_eq!(report.items[1].losses.count(L::HotpDeferred), 1);
    assert_eq!(report.losses.count(L::UnmappedSectionField), 2);
    assert_eq!(report.losses.count(L::PasskeyDeferred), 1);
    assert!(report.items.iter().all(|row| row.target.is_none()));
    let actions: Vec<_> = report
        .losses
        .iter()
        .map(|(code, _)| code.action())
        .collect();
    let output = format!("{report:?} {actions:?}");
    for marker in ["sentinel", "987654321", "otpauth:", "secret="] {
        assert!(!output.contains(marker));
    }
    let action = L::HotpDeferred.action();
    for instruction in [
        "unsupported",
        "authoritative counter",
        "synchronization",
        "re-enroll",
    ] {
        assert!(action.contains(instruction));
    }
    assert!(L::OtpDeferred.action().contains("HOTP"));
}

#[test]
fn no_hotp_inference_from_counter_parameters_labels_free_text_or_malformed_values() {
    use deephatch_import_preview::{LossCode as L, plan_1pux};
    let archive = with_data(
        br#"{"accounts":[{"vaults":[{"items":[
        {"categoryUuid":"001","state":"active","details":{"sections":[{"fields":[
            {"value":{"otp":"otpauth://totp/hotp?counter=9&issuer=hotp"}},
            {"value":{"otp":"otpauth://hotp.example/sentinel"}},
            {"value":{"otp":"otpauth://hotp@elsewhere/sentinel"}},
            {"value":{"otp":"otpauth://hotp2/sentinel"}},
            {"value":{"otp":"otpauth://hot\u00e9/sentinel"}},
            {"value":{"otp":"sentinel otpauth://hotp/sentinel"}},
            {"value":{"totp":null}},
            {"value":{"otp":{"counter":9,"label":"otpauth://hotp/sentinel"}}},
            {"value":{"otp":["otpauth://hotp/sentinel"]}},
            {"value":{"string":"otpauth://hotp/sentinel"}},
            {"value":{"concealed":"otpauth://hotp/sentinel"}}
        ]}]}}
    ]}]}]}"#,
    );
    let report = plan_1pux(&archive).unwrap();
    assert_eq!(report.losses.count(L::HotpDeferred), 0);
    assert_eq!(report.losses.count(L::OtpDeferred), 9);
    assert_eq!(report.losses.count(L::UnmappedSectionField), 2);
    assert_eq!(report.losses.count(L::ConcealedFieldDeferred), 1);
    assert!(!format!("{report:?}").contains("sentinel"));
}

#[test]
fn misplaced_hierarchy_collections_cannot_silently_shrink_an_inventory() {
    use deephatch_import_preview::{plan_1pux, review_1pux};
    use serde_json::json;
    let valid =
        json!({"accounts":[{"vaults":[{"items":[{"categoryUuid":"003","state":"active"}]}]}]});
    for (pointer, key) in [
        ("", "items"),
        ("", "vaults"),
        ("/accounts/0", "items"),
        ("/accounts/0", "accounts"),
        ("/accounts/0/vaults/0", "accounts"),
        ("/accounts/0/vaults/0", "vaults"),
        ("/accounts/0/vaults/0/items/0", "accounts"),
        ("/accounts/0/vaults/0/items/0", "vaults"),
        ("/accounts/0/vaults/0/items/0", "items"),
    ] {
        let mut data = valid.clone();
        data.pointer_mut(pointer).unwrap()[key] = json!([{"private":"sentinel-private"}]);
        let bytes = with_data(data.to_string().as_bytes());
        for error in [
            preview_1pux(&bytes).unwrap_err(),
            review_1pux(&bytes).unwrap_err(),
            plan_1pux(&bytes).unwrap_err(),
        ] {
            assert_eq!(error, PreviewError::InvalidExportData);
        }
    }
}

#[test]
fn unrelated_metadata_and_empty_extra_lists_leave_valid_counts_intact() {
    let data = br#"{"vaults":[],"metadata":{"items":[{"private":"sentinel-private"}]},
    "accounts":[{"items":42,"vaults":[{"attrs":{"accounts":["sentinel-private"]},
    "items":[{"categoryUuid":"001","state":"active","details":{"items":[{}]}}]}]}]}"#;
    let bytes = with_data(data);
    assert_eq!(preview(&bytes).active_items, 1);
    assert_eq!(
        deephatch_import_preview::plan_1pux(&bytes)
            .unwrap()
            .preview
            .active_items,
        1
    );
}

#[test]
fn duplicate_collection_keys_cannot_hide_items_with_an_empty_replacement() {
    for data in [
        br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","state":"active"}],"items":[]}]}]}"#.as_slice(),
        br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"001","state":"active"}]}]}],"items":[{"title":"sentinel-private"}],"it\u0065ms":[]}"#,
    ] {
        assert_eq!(err(&with_data(data)), PreviewError::InvalidExportData);
    }
}
