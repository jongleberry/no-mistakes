struct Value;
#[path = "support/deref.rs"]
mod deref;

fn predicate(value: &str) -> bool {
    value.starts_with("yes")
}

#[test]
fn checks() -> anyhow::Result<()> {
    anyhow::ensure!(predicate(&Value), "failed");
    Ok(())
}
