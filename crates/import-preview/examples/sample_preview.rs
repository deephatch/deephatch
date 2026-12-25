//! Print counts and fixed review codes only.
use deephatch_import_preview::sample::{Kind, Omission, Source, preview};

fn main() -> Result<(), deephatch_import_preview::PreviewError> {
    for source in [Source::OnePassword, Source::Bitwarden] {
        let rows = preview(source)?;
        println!("{source:?} items={}", rows.len());
        for kind in [
            Kind::SecureNote,
            Kind::Login,
            Kind::Card,
            Kind::Identity,
            Kind::Other,
        ] {
            let count = rows.iter().filter(|row| row.kind == kind).count();
            println!("  {kind:?} items={count}");
        }
        for code in [
            Omission::Credentials,
            Omission::CustomFields,
            Omission::History,
            Omission::Hotp,
            Omission::Totp,
            Omission::Passkey,
            Omission::Files,
            Omission::Inactive,
            Omission::UnsupportedType,
        ] {
            let count = rows
                .iter()
                .filter(|row| row.omissions.contains(&code))
                .count();
            println!("  {code:?} affected_items={count}");
        }
        for row in rows {
            println!("  {row:?}");
        }
    }
    Ok(())
}
