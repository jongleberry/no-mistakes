use std::error::Error;
use std::fmt::Formatter;

fn main() -> Result<(), Box<dyn Error>> {
    let _ = lantern_audit::encode(b"hi");
    let _s = String::new();
    Ok(())
}

#[allow(dead_code)]
fn _fmt(_: &mut Formatter<'_>) {}
