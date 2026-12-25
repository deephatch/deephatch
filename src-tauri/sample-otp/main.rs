//! Private developer sample. No accounts, files or user-supplied seed material.
#[cfg(not(debug_assertions))]
compile_error!("The sample OTP host is for private debug builds only.");

#[path = "../sample-import/backend.rs"]
mod backend;

fn current() -> Option<(String, u64)> {
    let value = deephatch_synthetic_totp::current_code()?;
    Some((value.code, value.expires_at_ms))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    deephatch_desktop::run_sample_otp(backend::adapter(), current)?;
    Ok(())
}
