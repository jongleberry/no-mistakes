#[test]
fn checks() -> anyhow::Result<()> {
    anyhow::ensure!(subject::value() == true, "failed");
    Ok(())
}
