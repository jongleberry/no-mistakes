#[test]
fn checks() -> anyhow::Result<()> {
    if !subject::value() { anyhow::bail!("failed"); }
    Ok(())
}
