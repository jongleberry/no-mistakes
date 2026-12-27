#[test]
fn checks() -> anyhow::Result<()> {
    anyhow::ensure!(subject::value() == true);
    Ok(())
}
