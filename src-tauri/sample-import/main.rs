//! Private developer demo with two embedded synthetic sources.
#[cfg(not(debug_assertions))]
compile_error!("The sample import host is for private debug builds only.");

mod backend;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    deephatch_desktop::run_sample_import(backend::adapter())?;
    Ok(())
}
