//! Private developer demo with two embedded synthetic sources.
#[cfg(not(debug_assertions))]
compile_error!("The sample import host is for private debug builds only.");

use deephatch_desktop::{ImportBackend, ImportRow, ImportSource, run_sample_import};
use deephatch_import_preview::sample::{self, Kind, Mapping, Omission, Source};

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
    run_sample_import(ImportBackend { preview, note })?;
    Ok(())
}
