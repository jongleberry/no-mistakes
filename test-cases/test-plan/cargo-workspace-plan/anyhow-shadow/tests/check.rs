use std::panic as bail;
#[test]
fn checks() -> anyhow::Result<()> {
    if !subject::value() { bail!("failed"); }
    Ok(())
}
