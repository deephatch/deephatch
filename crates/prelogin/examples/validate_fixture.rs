//! Developer smoke-check for an authorized synthetic response; emits only a verdict.

use std::io::{self, Read};
use std::process::ExitCode;

use deephatch_prelogin::{MAX_PRELOGIN_BYTES, decode_password_prelogin};

fn main() -> ExitCode {
    let mut bytes = Vec::new();
    if io::stdin()
        .lock()
        .take(MAX_PRELOGIN_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        eprintln!("Prelogin smoke: input could not be read");
        return ExitCode::FAILURE;
    }
    match decode_password_prelogin(&bytes) {
        Ok(_) => {
            println!("Prelogin smoke: accepted structured password prelogin and KDF policy");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("Prelogin smoke: rejected ({reason:?})");
            ExitCode::FAILURE
        }
    }
}
