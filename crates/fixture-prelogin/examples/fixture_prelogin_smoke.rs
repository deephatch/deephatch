//! Developer-only smoke check. Accepts a local fixture CA, never a credential.

use std::{env, fs::File, io::Read, process::ExitCode};

use deephatch_fixture_prelogin::{MAX_FIXTURE_CA_BYTES, fetch_fixture_prelogin};
use deephatch_prelogin::SaltSource;

fn run() -> Result<(), &'static str> {
    let mut args = env::args_os().skip(1);
    let ca_path = args.next().ok_or("supply the fixture CA PEM path")?;
    if args.next().is_some() {
        return Err("supply only the fixture CA PEM path");
    }
    let mut pem = Vec::with_capacity(MAX_FIXTURE_CA_BYTES + 1);
    File::open(ca_path)
        .and_then(|file| {
            file.take(MAX_FIXTURE_CA_BYTES as u64 + 1)
                .read_to_end(&mut pem)
        })
        .map_err(|_| "could not read fixture CA PEM")?;
    let accepted = match fetch_fixture_prelogin(&pem) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("Fixture prelogin rejected: {error:?}");
            return Err("fixture request did not validate");
        }
    };
    let kdf = accepted.kdf().parameters();
    if accepted.salt_source() != SaltSource::VaultwardenLoopbackAccount
        || (
            kdf.algorithm,
            kdf.iterations,
            kdf.memory_mib,
            kdf.parallelism,
        ) != (1, 6, Some(32), Some(4))
    {
        return Err("fixture KDF or salt provenance differs from the pinned round-trip fixture");
    }
    println!(
        "Fixture prelogin accepted: verified HTTPS, Argon2id 6/32/4, loopback account salt provenance"
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("Fixture smoke failed: {reason}");
            ExitCode::FAILURE
        }
    }
}
