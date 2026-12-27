use anyhow::{anyhow, bail, ensure};
#[test]
fn checks() -> anyhow::Result<()> {
    ensure!(subject::value(), "failed");
    if !subject::value() { bail!("failed"); }
    let _ = anyhow!("{}", include_str!("../fixtures/message.txt"));
    Ok(())
}
