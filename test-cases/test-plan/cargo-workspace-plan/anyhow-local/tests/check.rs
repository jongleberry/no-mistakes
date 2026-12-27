mod anyhow { pub use std::panic as bail; }
#[test]
fn checks() -> ::anyhow::Result<()> {
    if !subject::value() { anyhow::bail!("failed"); }
    Ok(())
}
