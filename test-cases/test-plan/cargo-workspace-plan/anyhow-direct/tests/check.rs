#[test]
fn checks() -> anyhow::Result<()> {
    anyhow::ensure!(subject::value(), "failed");
    let _ = anyhow::anyhow!("failed");
    if !subject::value() { anyhow::bail!("failed"); }
    Ok(())
}
