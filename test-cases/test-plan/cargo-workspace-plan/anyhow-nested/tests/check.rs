#[test]
fn checks() -> anyhow::Result<()> {
    anyhow::ensure!(dbg!(subject::value()), "failed");
    Ok(())
}
