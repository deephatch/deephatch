//! Synthetic, benign `.1pux` archive fixtures for the read-only inventory
//! preview. No real exports, no secrets, no network. All strings that carry
//! user data in a real export are replaced with fixed sentinels so tests can
//! also prove they never surface in Debug output.

use std::io::{Cursor, Write};

use zip::CompressionMethod;
use zip::write::{SimpleFileOptions, ZipWriter};

pub const SENTINEL_ACCOUNT_NAME: &str = "sentinel-account-name-4f8a";
pub const SENTINEL_ACCOUNT_EMAIL: &str = "sentinel-account-email-77b1";
pub const SENTINEL_VAULT_NAME: &str = "sentinel-vault-name-2e5c";
pub const SENTINEL_TITLE: &str = "sentinel-title-7c31";
pub const SENTINEL_PASSWORD: &str = "sentinel-password-4f8a2";
pub const SENTINEL_NOTES: &str = "sentinel-notes-1b9f";
pub const SENTINEL_PWH: &str = "sentinel-password-history-6a44";
pub const SENTINEL_SECTION: &str = "sentinel-section-title-3d08";
pub const SENTINEL_FIELD: &str = "sentinel-section-field-c917";
pub const SENTINEL_DOC_NAME: &str = "sentinel-doc-filename-9d2e";
pub const SENTINEL_FILE_CHILD: &str = "sentinel-archive-child-5b60";

pub const ATTRIBUTES_V3: &[u8] =
    br#"{"version":3,"description":"1Password Unencrypted Export","createdAt":1585333569}"#;

/// One account, one vault, six items covering every aggregate bucket and
/// every warning trigger, plus one `files/` child.
pub const DATA_FULL: &[u8] = br#"{"accounts":[{"attrs":{"accountName":"sentinel-account-name-4f8a","email":"sentinel-account-email-77b1"},"vaults":[{"attrs":{"name":"sentinel-vault-name-2e5c"},"items":[
{"categoryUuid":"001","state":"active","overview":{"title":"sentinel-title-7c31"},"details":{"loginFields":[{"designation":"password","value":"sentinel-password-4f8a2"}]}},
{"categoryUuid":"002","state":"archived","details":{}},
{"categoryUuid":"003","state":"active","details":{"notesPlain":"sentinel-notes-1b9f"}},
{"categoryUuid":"004","state":"active","details":{}},
{"categoryUuid":"099","state":"active","details":{"passwordHistory":[{"value":"sentinel-password-history-6a44"}],"sections":[{"title":"sentinel-section-title-3d08","fields":[{"value":{"concealed":"sentinel-section-field-c917"}}]}]}},
{"categoryUuid":"001","state":"active","details":{"documentAttributes":{"fileName":"sentinel-doc-filename-9d2e"}},"file":{"attrs":{},"path":"files/sentinel-archive-child-5b60"}}
]}]}]}"#;

/// Small bitwise CRC-32 (IEEE) so crafted fixtures carry truthful CRCs.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = 0 == (crc & 1);
            let shifted = crc >> 1;
            crc = if mask { shifted } else { shifted ^ 0xEDB8_8320 };
        }
    }
    !crc
}

/// Build a well-formed ZIP with deflate (or stored) entries via the zip
/// writer, so compressed fixtures carry valid deflate streams.
pub fn build_1pux(entries: &[(&str, &[u8])], method: CompressionMethod) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
        let options = SimpleFileOptions::default().compression_method(method);
        writer.start_file(*name, options).expect("start entry");
        writer.write_all(body).expect("write entry body");
    }
    writer.finish().expect("finish zip").into_inner()
}

/// Craft a minimal ZIP32 archive by hand so tests can set arbitrary declared
/// header fields (sizes, flags, compression method, raw name bytes) that the
/// zip writer would never produce. Everything here is synthetic and benign;
/// only header metadata is lied about, never content.
pub struct CraftedEntry<'a> {
    pub name: &'a [u8],
    pub flags: u16,
    pub method: u16,
    pub compressed: u32,
    pub declared_uncompressed: u32,
    pub body: &'a [u8],
}

/// Honest stored entry: true sizes, method 0, real CRC.
pub fn stored<'a>(name: &'a str, body: &'a [u8]) -> CraftedEntry<'a> {
    CraftedEntry {
        name: name.as_bytes(),
        flags: 0,
        method: 0,
        compressed: body.len() as u32,
        declared_uncompressed: body.len() as u32,
        body,
    }
}

pub fn craft_1pux(entries: &[CraftedEntry<'_>]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for entry in entries {
        let name = entry.name;
        let crc = crc32(entry.body);
        let offset = out.len() as u32;
        // Local file header.
        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&entry.flags.to_le_bytes());
        out.extend_from_slice(&entry.method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&entry.compressed.to_le_bytes());
        out.extend_from_slice(&entry.declared_uncompressed.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name);
        out.extend_from_slice(entry.body);
        // Central directory file header.
        central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&entry.flags.to_le_bytes());
        central.extend_from_slice(&entry.method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&entry.compressed.to_le_bytes());
        central.extend_from_slice(&entry.declared_uncompressed.to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name);
    }
    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);
    // End of central directory.
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    out
}

/// A well-formed accepted archive: attributes v3 + full data + one files
/// child, deflate-compressed like a real export.
pub fn good_1pux() -> Vec<u8> {
    build_1pux(
        &[
            ("export.attributes", ATTRIBUTES_V3),
            ("export.data", DATA_FULL),
            ("files/sentinel-archive-child-5b60", b"synthetic bytes"),
        ],
        CompressionMethod::Deflated,
    )
}
