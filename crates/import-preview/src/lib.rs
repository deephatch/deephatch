//! Offline inventory and field-level loss preview for synthetic 1PUX.
//! Reports contain only counts, ordinals and fixed codes. The separate sample
//! action uses built-in examples. Native staging requires explicit approval
//! for a selected fictional Secure Note.

pub mod coverage;
mod loss;
pub mod sample;
mod schema;
pub mod stage;

pub use loss::{
    CandidateCounts, CandidateTarget, FieldCandidate, LossCode, LossCounts, LossItem, LossReport,
};

use std::{
    collections::BTreeSet,
    fmt,
    io::{Cursor, Read},
};

// Select the audited pure-Rust deflate backend rather than zip's default set.
use flate2 as _;
use zip::{
    CompressionMethod, ZipArchive,
    read::{ArchiveOffset, Config},
    unstable::read::ZipIterable,
};

/// Maximum accepted input in bytes, shared with the bounded stdin reader.
pub const MAX_ARCHIVE: usize = 8 * 1024 * 1024;
const MAX_ENTRIES: usize = 128;
const MAX_NAME: usize = 256;
const MAX_ENTRY: u64 = 8 * 1024 * 1024;
const MAX_EXPANDED: u64 = 24 * 1024 * 1024;
const MAX_RATIO: u64 = 200;
const MAX_ATTRIBUTES: u64 = 64 * 1024;
const MAX_DATA: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub accounts: usize,
    pub vaults: usize,
    pub active_items: usize,
    pub archived_items: usize,
    pub trashed_items: usize,
    pub items: Categories,
    /// Count of direct `files/` entries, including unreferenced ones.
    pub archive_files: usize,
    pub warnings: Warnings,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Categories {
    pub login: usize,
    pub credit_card: usize,
    pub secure_note: usize,
    pub identity: usize,
    pub unclassified: usize,
    counts: [usize; coverage::CATEGORIES.len()],
}

impl Categories {
    pub fn count(&self, category: coverage::Category) -> usize {
        self.counts[category as usize]
    }

    fn record(&mut self, category: coverage::Category) {
        self.counts[category as usize] += 1;
        use coverage::Category::*;
        match category {
            Login => self.login += 1,
            CreditCard => self.credit_card += 1,
            SecureNote => self.secure_note += 1,
            Identity => self.identity += 1,
            Unknown => self.unclassified += 1,
            _ => {}
        }
    }
}

/// Nonexclusive item counts, not counts of successfully mapped fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Warnings {
    pub items_with_password_history: usize,
    pub items_with_documents_or_attachments: usize,
    pub items_with_section_fields: usize,
    pub items_unknown_category: usize,
}

const MAX_REVIEW_ITEMS: usize = 128;

/// Selected manual-review reasons only, not an assessment of importability.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewReport {
    pub preview: Preview,
    pub items: Vec<ReviewItem>,
    /// Additional flagged items not shown; inventory counts still cover the whole archive.
    pub omitted: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewItem {
    /// One-based position across accounts, vaults and items in this input only.
    /// Not a stable identifier, source UUID, or resume token.
    pub ordinal: usize,
    pub reasons: ReviewReasons,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReviewReasons {
    pub not_active: bool,
    pub unclassified_category: bool,
    pub known_without_mapping: bool,
    pub password_history: bool,
    pub section_fields: bool,
    pub files_referenced: bool,
}

/// Fixed categories: errors never include source filenames, JSON or nested errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PreviewError {
    InputTooLarge,
    ArchiveUnreadable,
    TooManyEntries,
    EntryNameInvalid,
    DuplicateEntryName,
    UnexpectedArchiveEntry,
    EntryEncrypted,
    UnsupportedEntryCompression,
    UnsupportedEntryType,
    DeclaredEntryTooLarge,
    DeclaredTotalTooLarge,
    CompressionRatioExcessive,
    MissingExportEntry,
    ExportAttributesTooLarge,
    ExportDataTooLarge,
    InvalidEntryBody,
    ExportDepthExceeded,
    InvalidExportAttributes,
    UnsupportedExportVersion,
    InvalidExportData,
}

impl fmt::Display for PreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Import preview rejected: {self:?}")
    }
}

impl std::error::Error for PreviewError {}

/// Inventory a bounded version 3 archive supplied in memory. Opens no paths and
/// uses no network. It does not sanitize or erase the caller's unencrypted input.
pub fn preview_1pux(bytes: &[u8]) -> Result<Preview, PreviewError> {
    inventory_1pux(bytes, false).map(|report| report.preview)
}

/// Report the first 128 flagged items in source order, without returning values.
/// A missing row does not mean an item or any of its fields can be imported.
/// The report uses the same bounds and validation as the aggregate inventory.
pub fn review_1pux(bytes: &[u8]) -> Result<ReviewReport, PreviewError> {
    inventory_1pux(bytes, true)
}

/// Report source field candidates and potential losses in a synthetic version 3
/// archive supplied in memory. Check every attachment stream before returning
/// a report. ZIP length and CRC checks do not establish provenance, matching
/// contents at a destination, or safe transfer.
pub fn plan_1pux(bytes: &[u8]) -> Result<LossReport, PreviewError> {
    checked_plan(bytes).map(|(report, _)| report)
}

fn checked_plan(bytes: &[u8]) -> Result<(LossReport, Vec<u8>), PreviewError> {
    let mut source = read_1pux(bytes)?;
    let preview = schema::inventory(&source.data, source.files, false)?.preview;
    let mut names = Vec::with_capacity(source.files);
    for index in 0..source.archive.len() {
        let entry = source
            .archive
            .by_index(index)
            .map_err(|_| PreviewError::InvalidEntryBody)?;
        let name =
            std::str::from_utf8(entry.name_raw()).map_err(|_| PreviewError::EntryNameInvalid)?;
        if !name.starts_with("files/") || name == "files/" {
            continue;
        }
        names.push(name.to_owned());
        // Metadata bounds the sum of declared sizes. Read one extra byte
        // to force the ZIP reader's EOF/CRC check or reject excess output.
        let declared = entry.size();
        let observed = std::io::copy(&mut entry.take(declared + 1), &mut std::io::sink())
            .map_err(|_| PreviewError::InvalidEntryBody)?;
        if observed != declared {
            return Err(PreviewError::InvalidEntryBody);
        }
    }
    let report = loss::plan(&source.data, preview, names.iter().map(String::as_str))?;
    Ok((report, source.data))
}

fn inventory_1pux(bytes: &[u8], include_review: bool) -> Result<ReviewReport, PreviewError> {
    let source = read_1pux(bytes)?;
    schema::inventory(&source.data, source.files, include_review)
}

struct ArchiveData<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    data: Vec<u8>,
    files: usize,
}

fn read_1pux(bytes: &[u8]) -> Result<ArchiveData<'_>, PreviewError> {
    use PreviewError as E;
    if bytes.len() > MAX_ARCHIVE {
        return Err(E::InputTooLarge);
    }
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    // Check the declared entry count before building an indexed archive. The
    // pinned iterable preserves exact duplicates and checks their local headers.
    let mut metadata = ZipIterable::try_new(Cursor::new(bytes), config)
        .map_err(|_| E::ArchiveUnreadable)?
        .enforce_header_consistency(true);
    let entries = metadata.len();
    if entries > MAX_ENTRIES {
        return Err(E::TooManyEntries);
    }
    let mut seen = BTreeSet::new();
    let (mut attributes, mut data, mut files, mut expanded) = (false, false, 0, 0);
    let mut unexpected_case = false;
    for entry in metadata.files().map_err(|_| E::ArchiveUnreadable)? {
        let entry = entry.map_err(|_| E::ArchiveUnreadable)?;
        let raw = entry.name_raw();
        if raw.len() > MAX_NAME || raw.is_empty() {
            return Err(E::EntryNameInvalid);
        }
        let name = std::str::from_utf8(raw).map_err(|_| E::EntryNameInvalid)?;
        if entry.name().map_err(|_| E::EntryNameInvalid)?.as_ref() != name {
            return Err(E::EntryNameInvalid);
        }
        validate_name(name)?;
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(E::DuplicateEntryName);
        }
        let size = entry.size();
        let compressed = entry.compressed_size();
        if entry.encrypted() {
            return Err(E::EntryEncrypted);
        }
        if !matches!(
            entry.compression(),
            CompressionMethod::Stored | CompressionMethod::Deflated
        ) {
            return Err(E::UnsupportedEntryCompression);
        }
        let directory = name.eq_ignore_ascii_case("files/");
        unexpected_case |=
            !(matches!(name, "export.attributes" | "export.data") || name.starts_with("files/"));
        let expected_mode = if directory { 0o040_000 } else { 0o100_000 };
        let entry_mode = entry.unix_mode().map_or(0, |m| m & 0o170_000);
        if entry.is_symlink()
            || entry.is_dir() != directory
            || (entry_mode != 0 && entry_mode != expected_mode)
            || (directory && (size != 0 || compressed != 0))
        {
            return Err(E::UnsupportedEntryType);
        }
        if size > MAX_ENTRY {
            return Err(E::DeclaredEntryTooLarge);
        }
        expanded += size; // each size and the entry count were bounded above
        if expanded > MAX_EXPANDED {
            return Err(E::DeclaredTotalTooLarge);
        }
        match name {
            "export.attributes" => {
                if size > MAX_ATTRIBUTES {
                    return Err(E::ExportAttributesTooLarge);
                }
                attributes = true;
            }
            "export.data" => {
                if size > MAX_DATA {
                    return Err(E::ExportDataTooLarge);
                }
                data = true;
            }
            "files/" => (),
            _ => files += 1, // validate_name permits only direct files/ children here
        }
        if size > compressed.saturating_mul(MAX_RATIO) {
            return Err(E::CompressionRatioExcessive);
        }
        if entry.compression() == CompressionMethod::Stored && compressed != size {
            return Err(E::InvalidEntryBody);
        }
    }
    if unexpected_case {
        return Err(E::UnexpectedArchiveEntry);
    }
    if !(attributes && data) {
        return Err(E::MissingExportEntry);
    }
    let mut archive =
        ZipArchive::with_config(config, Cursor::new(bytes)).map_err(|_| E::ArchiveUnreadable)?;
    if archive.len() != entries || archive.has_duplicate_names() {
        return Err(E::ArchiveUnreadable);
    }
    // The indexed reader also detects overlapping and unlisted local entries.
    archive
        .validate_header_consistency()
        .map_err(|_| E::ArchiveUnreadable)?;
    let attributes = read_json(&mut archive, "export.attributes", MAX_ATTRIBUTES)?;
    schema::check_version(&attributes)?;
    let data = read_json(&mut archive, "export.data", MAX_DATA)?;
    Ok(ArchiveData {
        archive,
        data,
        files,
    })
}

fn validate_name(name: &str) -> Result<(), PreviewError> {
    use PreviewError as E;
    let path = name.strip_suffix('/').unwrap_or(name);
    for part in path.split('/') {
        let base = part
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ["COM", "LPT"].iter().any(|prefix| {
                base.strip_prefix(prefix).is_some_and(|suffix| {
                    matches!(suffix.as_bytes(), [b'0'..=b'9']) || matches!(suffix, "¹" | "²" | "³")
                })
            });
        if part.is_empty()
            || matches!(part, "." | "..")
            || part.ends_with(['.', ' '])
            || reserved
            || part.chars().any(|c| {
                c.is_control() || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
            })
        {
            return Err(E::EntryNameInvalid);
        }
    }
    // Case variants are allowed through this shape test only so the caller can
    // detect collisions independently of ordering. The final match is exact.
    let folded = name.to_ascii_lowercase();
    if matches!(
        folded.as_str(),
        "export.attributes" | "export.data" | "files/"
    ) || folded
        .strip_prefix("files/")
        .is_some_and(|part| !part.contains('/'))
    {
        Ok(())
    } else {
        Err(E::UnexpectedArchiveEntry)
    }
}

fn read_json(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    name: &str,
    cap: u64,
) -> Result<Vec<u8>, PreviewError> {
    use PreviewError as E;
    let mut entry = archive.by_name(name).map_err(|_| E::InvalidEntryBody)?;
    let declared = entry.size();
    if declared > cap {
        return Err(E::InvalidEntryBody);
    }
    let mut bytes = Vec::new();
    // Require EOF (including the ZIP reader's CRC check). One extra byte is
    // sufficient to reject incorrect declared lengths without unbounded reads.
    entry
        .by_ref()
        .take(declared + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| E::InvalidEntryBody)?;
    if bytes.len() as u64 != declared {
        return Err(E::InvalidEntryBody);
    }
    Ok(bytes)
}
