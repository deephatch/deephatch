//! Exercise the process boundary with synthetic data only.
#[allow(dead_code)]
mod fixtures;
use deephatch_import_preview::MAX_ARCHIVE;
use fixtures::*;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};
use zip::CompressionMethod;

fn run(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_onepux-inventory"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    for stream in [&output.stdout, &output.stderr] {
        let text = std::str::from_utf8(stream).unwrap();
        assert!(!text.contains("sentinel"));
        assert!(!text.contains("omitted-"));
        assert!(!text.contains("1Password sample"));
    }
    output
}

fn summary(args: &[&str], input: &[u8]) -> Value {
    let output = run(args, input);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    let object = json.as_object().unwrap();
    let counts = [
        "accounts",
        "vaults",
        "items",
        "active_items",
        "archived_items",
        "trashed_items",
        "archive_files",
        "unreferenced_file_entries",
        "items_needing_review",
        "migrated_items",
    ];
    assert_eq!(object.len(), counts.len() + 3);
    for key in counts {
        assert!(json[key].is_u64());
    }
    for (key, size) in [
        ("categories", 24),
        ("candidate_fields", 4),
        ("findings", 21),
    ] {
        let map = json[key].as_object().unwrap();
        assert_eq!(map.len(), size);
        assert!(map.values().all(Value::is_u64));
    }
    assert_eq!(json["migrated_items"], 0);
    json
}

fn rejected(args: &[&str], input: &[u8], status: i32, message: &str) {
    let out = run(args, input);
    assert_eq!(out.status.code(), Some(status));
    assert!(out.stdout.is_empty());
    assert_eq!(out.stderr, format!("{message}\n").as_bytes());
}

#[test]
fn built_in_sample_counts_findings_without_importing() {
    let report = summary(&["--sample"], &[]);
    assert_eq!(report["items"], 7);
    assert_eq!(report["items_needing_review"], 6);
    assert_eq!(report["findings"]["HotpDeferred"], 1);
    assert_eq!(report["findings"]["PasskeyDeferred"], 1);
    assert_eq!(
        report["candidate_fields"],
        json!({"Title":3,"LoginUsername":2,"LoginPassword":2,"NoteText":2})
    );
}

#[test]
fn secret_bearing_fields_and_attachment_are_reduced_to_counts() {
    let bytes = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            (
                "files/sentinel-archive-child-5b60",
                b"sentinel-file-content",
            ),
        ],
        CompressionMethod::Deflated,
    );
    let report = summary(&["--stdin"], &bytes);
    assert_eq!(report["items"], 6);
    assert_eq!(report["active_items"], 5);
    assert_eq!(report["archived_items"], 1);
    assert_eq!(report["categories"]["Login"], 2);
    assert_eq!(report["archive_files"], 1);
    assert_eq!(report["unreferenced_file_entries"], 0);
    assert_eq!(report["candidate_fields"]["LoginPassword"], 1);
    assert_eq!(report["findings"]["PasswordHistoryDeferred"], 1);
}

#[test]
fn review_counts_cover_items_after_the_row_limit() {
    let item = json!({"state":"active","categoryUuid":"999","details":{}});
    let data = json!({"accounts":[{"vaults":[{"items":vec![item;129]}]}]}).to_string();
    let input = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", data.as_bytes()),
        ],
        CompressionMethod::Stored,
    );
    let report = summary(&["--stdin"], &input);
    assert_eq!(report["items_needing_review"], 129);
    assert_eq!(report["categories"]["Unknown"], 129);
}

#[test]
fn invalid_arguments_and_damaged_input_do_not_echo_source_data() {
    let usage = "Usage: onepux-inventory --sample | --stdin";
    for args in [
        &[][..],
        &["sentinel-path"],
        &["--stdin", "sentinel-path"],
        &["--sample", "--stdin"],
    ] {
        rejected(args, &[], 2, usage);
    }
    let corrupted = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", b"{sentinel-private"),
        ],
        CompressionMethod::Stored,
    );
    for bytes in [&[][..], b"sentinel-invalid-zip", &corrupted] {
        rejected(
            &["--stdin"],
            bytes,
            4,
            "Invalid or unsupported 1PUX archive. Expected version 3.",
        );
    }
}

#[test]
fn archive_and_declared_json_limits_fail_closed() {
    rejected(
        &["--stdin"],
        &vec![0; MAX_ARCHIVE + 1],
        3,
        "1PUX safety limit exceeded: InputTooLarge. See README for limits.",
    );
    let oversized = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", &vec![0; 2 * 1024 * 1024 + 1]),
        ],
        CompressionMethod::Stored,
    );
    rejected(
        &["--stdin"],
        &oversized,
        3,
        "1PUX safety limit exceeded: ExportDataTooLarge. See README for limits.",
    );
}

#[test]
fn closed_output_pipe_reports_fixed_operational_failure() {
    let bytes = build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
        ],
        CompressionMethod::Stored,
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_onepux-inventory"))
        .arg("--stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The child must wait for input, so the reader is gone before any output.
    drop(child.stdout.take().unwrap());
    child.stdin.take().unwrap().write_all(&bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(5));
    assert_eq!(out.stderr, b"Inventory could not complete.\n");
}

#[test]
fn zero_recognized_items_are_inconclusive_even_for_valid_empty_archives() {
    let misplaced = json!({"accounts":[],"items":vec![json!({"categoryUuid":"001","state":"active","overview":{"title":"sentinel-private"}});1000]});
    for data in [
        json!({"accounts":[]}),
        json!({"accounts":[{"vaults":[{"items":[]}]}]}),
        misplaced,
    ] {
        let bytes = build_1pux(
            &[
                ("export.attributes", ATTRIBUTES_V3),
                ("export.data", data.to_string().as_bytes()),
            ],
            CompressionMethod::Stored,
        );
        let plan = deephatch_import_preview::plan_1pux(&bytes).unwrap();
        assert!(plan.items.is_empty());
        rejected(
            &["--stdin"],
            &bytes,
            6,
            "Inventory inconclusive. No items recognized. Check the source and export.",
        );
    }
}

#[test]
fn a_trashed_unknown_item_still_counts_without_candidate_fields() {
    let data =
        br#"{"accounts":[{"vaults":[{"items":[{"categoryUuid":"999","state":"trashed"}]}]}]}"#;
    let bytes = build_1pux(
        &[("export.attributes", ATTRIBUTES_V3), ("export.data", data)],
        CompressionMethod::Stored,
    );
    let report = summary(&["--stdin"], &bytes);
    assert_eq!(report["items"], 1);
    assert_eq!(report["trashed_items"], 1);
    assert_eq!(report["categories"]["Unknown"], 1);
    assert_eq!(report["items_needing_review"], 1);
}

#[test]
fn mixed_item_layout_does_not_report_one_item_as_the_whole_inventory() {
    for level in ["root", "account"] {
        let mut data =
            json!({"accounts":[{"vaults":[{"items":[{"categoryUuid":"003","state":"active"}]}]}]});
        let misplaced: Vec<_> = (1..1000).map(|n| json!({
            "categoryUuid":"001","state":"active","overview":{"title":format!("sentinel-private-{n}")}
        })).collect();
        let parent = if level == "root" {
            &mut data
        } else {
            &mut data["accounts"][0]
        };
        parent["items"] = Value::Array(misplaced);
        let bytes = build_1pux(
            &[
                ("export.attributes", ATTRIBUTES_V3),
                ("export.data", data.to_string().as_bytes()),
            ],
            CompressionMethod::Deflated,
        );
        rejected(
            &["--stdin"],
            &bytes,
            4,
            "Invalid or unsupported 1PUX archive. Expected version 3.",
        );
    }
}
