//! Offline, aggregate-only rehearsal. No file paths accepted.
use std::{
    collections::BTreeMap,
    env,
    io::{self, Read, Write},
    process::ExitCode,
};

use deephatch_import_preview::{
    FieldCandidate, LossCode, LossReport, MAX_ARCHIVE, PreviewError, coverage::CATEGORIES,
    plan_1pux, sample,
};
use serde_json::{Value, json};

enum Failure {
    Usage,
    Limit(PreviewError),
    Invalid,
    Inconclusive,
    Io,
}

impl From<PreviewError> for Failure {
    fn from(error: PreviewError) -> Self {
        use PreviewError::*;
        match error {
            InputTooLarge
            | TooManyEntries
            | DeclaredEntryTooLarge
            | DeclaredTotalTooLarge
            | CompressionRatioExcessive
            | ExportAttributesTooLarge
            | ExportDataTooLarge
            | ExportDepthExceeded => Self::Limit(error),
            _ => Self::Invalid,
        }
    }
}

fn inventory() -> Result<LossReport, Failure> {
    let mut args = env::args_os().skip(1);
    match (args.next().as_deref(), args.next()) {
        (Some(mode), None) if mode == "--sample" => sample::inventory().map_err(Into::into),
        (Some(mode), None) if mode == "--stdin" => {
            let mut bytes = Vec::new();
            io::stdin()
                .lock()
                .take(MAX_ARCHIVE as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| Failure::Io)?;
            plan_1pux(&bytes).map_err(Into::into)
        }
        _ => Err(Failure::Usage),
    }
}

// Project only counts indexed by fixed, fieldless enums. Never serialize the plan or rows.
fn summary(report: LossReport) -> Result<Value, Failure> {
    let p = report.preview;
    let items = p.active_items + p.archived_items + p.trashed_items;
    if items == 0 {
        return Err(Failure::Inconclusive);
    }
    let categories: BTreeMap<_, _> = CATEGORIES
        .iter()
        .map(|row| (format!("{:?}", row.category), p.items.count(row.category)))
        .collect();
    let candidates: BTreeMap<_, _> = FieldCandidate::ALL
        .into_iter()
        .map(|field| (format!("{field:?}"), report.candidates.count(field)))
        .collect();
    let findings: BTreeMap<_, _> = LossCode::ALL
        .into_iter()
        .map(|code| (format!("{code:?}"), report.losses.count(code)))
        .collect();
    Ok(json!({
        "accounts": p.accounts,
        "vaults": p.vaults,
        "items": items,
        "active_items": p.active_items,
        "archived_items": p.archived_items,
        "trashed_items": p.trashed_items,
        "archive_files": p.archive_files,
        "unreferenced_file_entries": report.unreferenced_file_entries,
        "items_needing_review": report.items_needing_review,
        "migrated_items": 0,
        "categories": categories,
        "candidate_fields": candidates,
        "findings": findings,
    }))
}

fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|_| {}));
    let result = std::panic::catch_unwind(|| {
        let counts = summary(inventory()?)?;
        let mut out = io::stdout().lock();
        writeln!(out, "{counts}")
            .and_then(|_| out.flush())
            .map_err(|_| Failure::Io)
    })
    .unwrap_or(Err(Failure::Io));
    let mut err = io::stderr().lock();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage) => {
            let _ = writeln!(err, "Usage: onepux-inventory --sample | --stdin");
            ExitCode::from(2)
        }
        Err(Failure::Limit(code)) => {
            let _ = writeln!(
                err,
                "1PUX safety limit exceeded: {code:?}. See README for limits."
            );
            ExitCode::from(3)
        }
        Err(Failure::Invalid) => {
            let _ = writeln!(
                err,
                "Invalid or unsupported 1PUX archive. Expected version 3."
            );
            ExitCode::from(4)
        }
        Err(Failure::Inconclusive) => {
            let _ = writeln!(
                err,
                "Inventory inconclusive. No items recognized. Check the source and export."
            );
            ExitCode::from(6)
        }
        Err(Failure::Io) => {
            let _ = writeln!(err, "Inventory could not complete.");
            ExitCode::from(5)
        }
    }
}
