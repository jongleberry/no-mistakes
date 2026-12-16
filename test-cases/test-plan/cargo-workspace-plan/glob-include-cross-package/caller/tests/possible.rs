enum Switch {
    On,
}

use Switch::*;

#[test]
fn possible() {
    let _ = On;
    let _ = include_str!("../../owner/fixtures/data.txt");
    let _ = include_bytes!("../../owner/fixtures/data.txt");
}
